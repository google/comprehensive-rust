// Adds two buttons next to "Run" on Everyday Unsafe playgrounds:
// - Miri, using Tree Borrows, via https://play.rust-lang.org/miri. Also shown
//   on `no_run` blocks.
// - Run with optimizations (release mode), via https://play.rust-lang.org/execute.
(function () {
  "use strict";

  if (
    !window.location.pathname.includes("/everyday-unsafe/") ||
    window.location.hash === "#speaker-notes-open"
  ) {
    return;
  }

  const PLAYGROUND_ORIGIN = "https://play.rust-lang.org";
  const ALLOWED_ENDPOINTS = new Set(["miri", "execute"]);
  const activeRequests = new WeakMap();

  function buildPlaygroundUrl(endpoint) {
    if (!ALLOWED_ENDPOINTS.has(endpoint)) {
      throw new Error("Invalid playground endpoint");
    }
    const url = new URL("/" + endpoint, PLAYGROUND_ORIGIN);
    if (url.origin !== PLAYGROUND_ORIGIN || url.protocol !== "https:") {
      throw new Error("Invalid playground endpoint");
    }
    return url.href;
  }

  function fetchWithTimeout(url, options, timeout, controller = null) {
    const activeController =
      controller ||
      (typeof AbortController === "function" ? new AbortController() : null);
    const fetchOptions = Object.assign(
      {
        credentials: "omit",
        referrerPolicy: "no-referrer",
      },
      options,
      activeController ? { signal: activeController.signal } : {},
    );
    let timerId;
    const clearTimer = () => clearTimeout(timerId);
    if (activeController && activeController.signal) {
      activeController.signal.addEventListener("abort", clearTimer, {
        once: true,
      });
    }
    const timeoutPromise = new Promise((_, reject) => {
      timerId = setTimeout(() => {
        if (activeController) {
          activeController.abort();
        }
        reject(new Error("timeout"));
      }, timeout);
    });
    return Promise.race([
      fetch(url, fetchOptions).then((response) => {
        if (!response.ok) {
          throw new Error("HTTP " + response.status);
        }
        return response;
      }),
      timeoutPromise,
    ]).finally(() => {
      clearTimeout(timerId);
      if (activeController && activeController.signal) {
        activeController.signal.removeEventListener("abort", clearTimer);
      }
    });
  }

  const PLAYGROUND_RUN_EVENT = "mdbook-playground-run";
  const observedBlocks = new WeakSet();

  function registerCancelListener(preBlock) {
    if (
      observedBlocks.has(preBlock) ||
      typeof preBlock.addEventListener !== "function"
    ) {
      return;
    }
    observedBlocks.add(preBlock);
    preBlock.addEventListener(PLAYGROUND_RUN_EVENT, (event) => {
      const current = activeRequests.get(preBlock);
      if (!current || (event && event.detail === current.token)) {
        return;
      }
      if (current.controller) {
        current.controller.abort();
      }
      activeRequests.set(preBlock, {
        controller: null,
        seq: current.seq + 1,
        token: null,
      });
    });
  }

  function cancelPendingRequest(preBlock) {
    const prev = activeRequests.get(preBlock);
    const nextSeq = prev ? prev.seq + 1 : 1;
    if (prev && prev.controller) {
      prev.controller.abort();
    }
    activeRequests.set(preBlock, {
      controller: null,
      seq: nextSeq,
      token: null,
    });
    return nextSeq;
  }

  function startRequest(preBlock) {
    registerCancelListener(preBlock);
    const seq = cancelPendingRequest(preBlock);
    const token = {};
    const controller =
      typeof AbortController === "function" ? new AbortController() : null;
    activeRequests.set(preBlock, { controller, seq, token });
    if (
      typeof CustomEvent === "function" &&
      typeof preBlock.dispatchEvent === "function"
    ) {
      preBlock.dispatchEvent(
        new CustomEvent(PLAYGROUND_RUN_EVENT, { detail: token }),
      );
    }
    return { controller, seq };
  }

  function isCurrentRequest(preBlock, seq) {
    const current = activeRequests.get(preBlock);
    return Boolean(current && current.seq === seq);
  }

  // Matches the request book.js builds for "Run".
  function baseParams(preBlock) {
    const codeBlock = preBlock.querySelector("code");
    if (!codeBlock || typeof playground_text !== "function") {
      return null;
    }
    const classes = codeBlock.classList;
    let code = playground_text(preBlock);
    if (typeof code !== "string") {
      return null;
    }
    if (!classes.contains("warnunused")) {
      code = "#![allow(unused)] " + code;
    }
    let edition = "2015";
    for (const e of ["2018", "2021", "2024"]) {
      if (classes.contains("edition" + e)) {
        edition = e;
      }
    }
    const tests = !code.includes("fn main") && code.includes("#[test]");
    // mdbook doesn't wrap editable blocks in `fn main`, so library-style
    // exercises would fail with E0601. Give them an empty one.
    if (!code.includes("fn main") && !tests) {
      code += "\nfn main() {}\n";
    }
    return { code, edition, tests };
  }

  function resultBlocks(preBlock) {
    let stderr = preBlock.querySelector(".result.stderr");
    if (!stderr) {
      stderr = document.createElement("code");
      stderr.className = "result stderr hljs nohighlight hidden";
      preBlock.append(stderr);
    }
    let stdout = preBlock.querySelector(".result.stdout");
    if (!stdout) {
      stdout = document.createElement("code");
      stdout.className = "result stdout hljs nohighlight";
      preBlock.append(stdout);
    }
    return { stdout, stderr };
  }

  function run(preBlock, endpoint, params, label) {
    const url = buildPlaygroundUrl(endpoint);
    const { controller, seq } = startRequest(preBlock);
    const { stdout, stderr } = resultBlocks(preBlock);
    stdout.textContent = label + "...";
    stdout.classList.remove("result-no-output");
    stderr.textContent = "";
    stderr.classList.add("hidden");

    fetchWithTimeout(
      url,
      {
        headers: { "Content-Type": "application/json" },
        method: "POST",
        mode: "cors",
        body: JSON.stringify(params),
      },
      60000,
      controller,
    )
      .then((response) => {
        if (!isCurrentRequest(preBlock, seq)) {
          return null;
        }
        return response.json();
      })
      .then((response) => {
        if (!isCurrentRequest(preBlock, seq)) {
          return;
        }
        if (
          !response ||
          typeof response !== "object" ||
          Array.isArray(response)
        ) {
          throw new Error("Invalid playground response");
        }
        const responseError =
          typeof response.error === "string" ? response.error : "";
        if (responseError !== "") {
          stdout.textContent = responseError;
          stdout.classList.remove("result-no-output");
          return;
        }
        const responseStdout =
          typeof response.stdout === "string" ? response.stdout : "";
        if (responseStdout.trim() === "") {
          stdout.textContent = "No output";
          stdout.classList.add("result-no-output");
        } else {
          stdout.textContent = responseStdout;
          stdout.classList.remove("result-no-output");
        }
        // Trim the Compiling/Finished/Running lines, as book.js does.
        const compileMsgRegex =
          /^[ \t]+Compiling [^\n]+\n[ \t]+Finished [^\n]+\n[ \t]+Running [^\n]+\n/;
        const rawStderr =
          typeof response.stderr === "string" ? response.stderr : "";
        let out = rawStderr.replace(compileMsgRegex, "");
        if (endpoint === "miri") {
          if (
            out.includes("error: memory leaked") &&
            !out.includes("Undefined Behavior")
          ) {
            out = "Remember: Leaking is not UB. Sound code can leak.\n\n" + out;
          }
          if (out.includes("can't call foreign function")) {
            out =
              "Miri can't run C code, so it can't check this call.\n\n" + out;
          }
        }
        const codeBlock = preBlock.querySelector("code");
        if (
          out.includes("could not compile") &&
          codeBlock &&
          codeBlock.classList.contains("compile_fail")
        ) {
          out = "As intended, this example doesn't compile.\n\n" + out;
        }
        if (out.trim() !== "") {
          stderr.classList.remove("hidden");
          stderr.textContent = out;
        }
      })
      .catch((error) => {
        if (!isCurrentRequest(preBlock, seq)) {
          return;
        }
        const message =
          error && typeof error.message === "string"
            ? error.message
            : String(error);
        stdout.textContent = "Playground Communication: " + message;
        stdout.classList.remove("result-no-output");
      });
  }

  function miri(preBlock) {
    const params = baseParams(preBlock);
    if (!params) {
      return;
    }
    params.aliasingModel = "tree";
    run(preBlock, "miri", params, "Running Miri (Tree Borrows)");
  }

  function runRelease(preBlock) {
    const params = baseParams(preBlock);
    if (!params) {
      return;
    }
    Object.assign(params, {
      backtrace: true,
      channel: params.code.includes("#![feature") ? "nightly" : "stable",
      mode: "release",
      crateType: "bin",
    });
    run(preBlock, "execute", params, "Running with optimizations");
  }

  function makeButton(className, title, icon, onClick) {
    const button = document.createElement("button");
    button.type = "button";
    button.className = className;
    button.title = title;
    button.setAttribute("aria-label", title);
    const template = document.getElementById(icon);
    const isTemplate =
      typeof HTMLTemplateElement !== "undefined"
        ? template instanceof HTMLTemplateElement
        : Boolean(template && template.tagName === "TEMPLATE");
    if (isTemplate && template.content) {
      button.replaceChildren(template.content.cloneNode(true));
    } else {
      button.textContent = title;
    }
    button.addEventListener("click", onClick);
    return button;
  }

  for (const preBlock of document.querySelectorAll(".playground")) {
    const playButton = preBlock.querySelector(".play-button");
    const code = preBlock.querySelector("code");
    if (!playButton || !code) {
      continue;
    }
    playButton.addEventListener("click", () => {
      cancelPendingRequest(preBlock);
    });
    const miriButton = makeButton(
      "miri-button",
      "Run with Miri (Tree Borrows)",
      "fa-bug",
      () => miri(preBlock),
    );
    const releaseButton = makeButton(
      "release-button",
      "Run with optimizations",
      "fa-gauge-high",
      () => runRelease(preBlock),
    );
    playButton.after(miriButton, releaseButton);

    // Follow book.js's "Run" visibility (it waits for the crate list), except
    // that Miri stays on `no_run` blocks: those are mostly UB demos, which
    // Miri runs safely.
    const noRun = code.classList.contains("no_run");
    const sync = () => {
      const shown =
        !playButton.hidden && !playButton.classList.contains("hidden");
      miriButton.hidden = !(shown || noRun);
      releaseButton.hidden = !shown;
    };
    sync();
    if (typeof MutationObserver === "function") {
      new MutationObserver(sync).observe(playButton, {
        attributes: true,
        attributeFilter: ["class", "hidden"],
      });
    }

    if (window.ace && code.classList.contains("editable")) {
      window.ace.edit(code).commands.addCommand({
        name: "miri",
        bindKey: { win: "Ctrl-Shift-Enter", mac: "Ctrl-Shift-Enter" },
        exec: () => miri(preBlock),
      });
    }
  }
})();
