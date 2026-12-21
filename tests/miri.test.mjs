import test from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import vm from "node:vm";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(__dirname, "..");

const miriSource = fs.readFileSync(
  path.join(repoRoot, "theme", "miri.js"),
  "utf8",
);
const bookSource = fs.readFileSync(
  path.join(repoRoot, "theme", "book.js"),
  "utf8",
);
const savePlaygroundsSource = fs.readFileSync(
  path.join(repoRoot, "theme", "save-playgrounds.js"),
  "utf8",
);

// Extract book.js helpers + codeSnippets() IIFE without themes/sidebar DOM.
const bookCodeSnippetsSource = (() => {
  const idx = bookSource.indexOf("\n(function themes()");
  assert.notEqual(idx, -1, "Expected themes() IIFE in theme/book.js");
  return bookSource.slice(0, idx);
})();

class ClassList {
  constructor(owner) {
    this._owner = owner;
    this._set = new Set();
  }
  _syncFromString(str) {
    this._set.clear();
    for (const part of String(str || "").split(/\s+/)) {
      if (part) {
        this._set.add(part);
      }
    }
  }
  add(...classes) {
    for (const c of classes) {
      if (c) {
        this._set.add(c);
      }
    }
  }
  remove(...classes) {
    for (const c of classes) {
      this._set.delete(c);
    }
  }
  contains(c) {
    return this._set.has(c);
  }
  toString() {
    return Array.from(this._set).join(" ");
  }
}

class DocumentFragment {
  constructor() {
    this.nodeType = 11;
    this.children = [];
  }
  append(...nodes) {
    for (const node of nodes) {
      this.appendChild(node);
    }
  }
  appendChild(node) {
    if (node instanceof DocumentFragment) {
      for (const child of node.children.slice()) {
        this.appendChild(child);
      }
      node.children = [];
      return node;
    }
    this.children.push(node);
    return node;
  }
  cloneNode(deep = false) {
    const copy = new DocumentFragment();
    if (deep) {
      for (const child of this.children) {
        copy.appendChild(child.cloneNode(true));
      }
    }
    return copy;
  }
}

class Element {
  constructor(tagName) {
    this.tagName = tagName.toUpperCase();
    this.nodeName = this.tagName;
    this.id = "";
    this.title = "";
    this.type = "";
    this.hidden = false;
    this.attributes = new Map();
    this.classList = new ClassList(this);
    this.children = [];
    this.parentNode = null;
    this._textContent = "";
    this._listeners = new Map();
    this.innerHTMLWrites = 0;
    this.innerTextWrites = 0;
    this._rawInnerHTML = "";
  }

  get parentElement() {
    return this.parentNode;
  }

  get firstChild() {
    return this.children[0] || null;
  }

  get className() {
    return this.classList.toString();
  }

  set className(val) {
    this.classList._syncFromString(val);
  }

  get textContent() {
    if (this.children.length === 0) {
      return this._textContent;
    }
    return this._textContent + this.children.map((c) => c.textContent).join("");
  }

  set textContent(val) {
    this._textContent = val === null || val === undefined ? "" : String(val);
    this.children = [];
  }

  get innerText() {
    return this.textContent;
  }

  set innerText(val) {
    this.innerTextWrites += 1;
    this.textContent = val;
  }

  get innerHTML() {
    return this._rawInnerHTML;
  }

  set innerHTML(val) {
    this.innerHTMLWrites += 1;
    this._rawInnerHTML = String(val);
  }

  setAttribute(name, value) {
    this.attributes.set(name, String(value));
    if (name === "id") {
      this.id = String(value);
    } else if (name === "title") {
      this.title = String(value);
    } else if (name === "class") {
      this.className = String(value);
    }
  }

  getAttribute(name) {
    return this.attributes.has(name) ? this.attributes.get(name) : null;
  }

  _expandNodes(nodes) {
    const out = [];
    for (const node of nodes) {
      if (node instanceof DocumentFragment) {
        out.push(...node.children);
        node.children = [];
      } else if (node) {
        out.push(node);
      }
    }
    return out;
  }

  appendChild(node) {
    const expanded = this._expandNodes([node]);
    for (const child of expanded) {
      child.parentNode = this;
      this.children.push(child);
    }
    return node;
  }

  append(...nodes) {
    for (const child of this._expandNodes(nodes)) {
      child.parentNode = this;
      this.children.push(child);
    }
  }

  insertBefore(newNode, refNode) {
    const expanded = this._expandNodes([newNode]);
    const idx = refNode ? this.children.indexOf(refNode) : -1;
    for (const child of expanded) {
      child.parentNode = this;
    }
    if (idx === -1) {
      this.children.push(...expanded);
    } else {
      this.children.splice(idx, 0, ...expanded);
    }
    return newNode;
  }

  after(...nodes) {
    if (!this.parentNode) {
      return;
    }
    const siblings = this.parentNode.children;
    const idx = siblings.indexOf(this);
    if (idx === -1) {
      return;
    }
    const expanded = this._expandNodes(nodes);
    for (const child of expanded) {
      child.parentNode = this.parentNode;
    }
    siblings.splice(idx + 1, 0, ...expanded);
  }

  replaceChildren(...nodes) {
    this._textContent = "";
    this.children = [];
    this.append(...nodes);
  }

  cloneNode(deep = false) {
    const copy =
      this instanceof HTMLTemplateElement
        ? new HTMLTemplateElement()
        : new Element(this.tagName);
    copy.id = this.id;
    copy.title = this.title;
    copy.type = this.type;
    copy.hidden = this.hidden;
    copy.className = this.className;
    copy._textContent = this._textContent;
    for (const [k, v] of this.attributes.entries()) {
      copy.attributes.set(k, v);
    }
    if (deep) {
      for (const child of this.children) {
        copy.appendChild(child.cloneNode(true));
      }
      if (this instanceof HTMLTemplateElement) {
        copy.content = this.content.cloneNode(true);
      }
    }
    return copy;
  }

  addEventListener(type, fn) {
    if (!this._listeners.has(type)) {
      this._listeners.set(type, []);
    }
    this._listeners.get(type).push(fn);
  }

  click() {
    const listeners = this._listeners.get("click") || [];
    for (const fn of listeners.slice()) {
      fn.call(this, { target: this });
    }
  }

  dispatchEvent(event) {
    const listeners = this._listeners.get(event.type) || [];
    for (const fn of listeners.slice()) {
      fn.call(this, event);
    }
    return true;
  }

  querySelectorAll(selector) {
    const parts = selector.trim().split(/\s+/);
    const matches = [];
    const visit = (node, ancestors) => {
      for (const child of node.children) {
        if (matchesSelectorParts(child, ancestors, parts)) {
          matches.push(child);
        }
        visit(child, ancestors.concat(child));
      }
    };
    visit(this, [this]);
    return matches;
  }

  querySelector(selector) {
    return this.querySelectorAll(selector)[0] || null;
  }
}

class HTMLTemplateElement extends Element {
  constructor() {
    super("template");
    this.content = new DocumentFragment();
  }
}

function matchesSimple(el, simple) {
  const segments = simple.split(".");
  const tag = segments[0];
  const classes = segments.slice(1);
  if (tag && el.tagName !== tag.toUpperCase()) {
    return false;
  }
  for (const cls of classes) {
    if (!el.classList.contains(cls)) {
      return false;
    }
  }
  return true;
}

function matchesSelectorParts(el, ancestors, parts) {
  if (!matchesSimple(el, parts[parts.length - 1])) {
    return false;
  }
  let partIdx = parts.length - 2;
  for (let i = ancestors.length - 1; i >= 0 && partIdx >= 0; i--) {
    if (matchesSimple(ancestors[i], parts[partIdx])) {
      partIdx -= 1;
    }
  }
  return partIdx < 0;
}

class FakeDocument {
  constructor() {
    this.body = new Element("body");
  }
  createElement(tag) {
    if (tag.toLowerCase() === "template") {
      return new HTMLTemplateElement();
    }
    return new Element(tag);
  }
  getElementById(id) {
    const search = (node) => {
      for (const child of node.children) {
        if (child.id === id) {
          return child;
        }
        const nested = search(child);
        if (nested) {
          return nested;
        }
      }
      return null;
    };
    return search(this.body);
  }
  querySelectorAll(selector) {
    return this.body.querySelectorAll(selector);
  }
  querySelector(selector) {
    return this.body.querySelector(selector);
  }
}

function createFakeTimers() {
  let nextId = 1;
  const timers = new Map();
  return {
    timers,
    setTimeout(fn, delay) {
      const id = nextId++;
      timers.set(id, { id, fn, delay, cleared: false, fired: false });
      return id;
    },
    clearTimeout(id) {
      const entry = timers.get(id);
      if (entry) {
        entry.cleared = true;
      }
    },
    triggerAll() {
      for (const entry of timers.values()) {
        if (!entry.cleared && !entry.fired) {
          entry.fired = true;
          entry.fn();
        }
      }
    },
  };
}

function createDeferred() {
  let resolve;
  let reject;
  const promise = new Promise((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}

async function flushMicrotasks() {
  await new Promise((resolve) => setImmediate(resolve));
  await new Promise((resolve) => setImmediate(resolve));
}

function createPlayground(document, options = {}) {
  const {
    codeText = "fn main() {}",
    codeClasses = "language-rust",
    withPlayButton = true,
    withCode = true,
    playHidden = false,
  } = options;
  const pre = document.createElement("pre");
  pre.className = "playground";
  const buttons = document.createElement("div");
  buttons.className = "buttons";
  pre.append(buttons);
  let playButton = null;
  if (withPlayButton) {
    playButton = document.createElement("button");
    playButton.className = "play-button";
    playButton.hidden = playHidden;
    buttons.append(playButton);
  }
  let code = null;
  if (withCode) {
    code = document.createElement("code");
    code.className = codeClasses;
    code.textContent = codeText;
    pre.append(code);
  }
  document.body.append(pre);
  return { pre, buttons, playButton, code };
}

function addTemplate(document, id, childTag = "svg") {
  const tpl = document.createElement("template");
  tpl.id = id;
  const icon = document.createElement(childTag);
  icon.className = "icon-" + id;
  tpl.content.append(icon);
  document.body.append(tpl);
  return tpl;
}

function createMiriEnv(options = {}) {
  const document = options.document || new FakeDocument();
  const timers = createFakeTimers();
  const fetchCalls = [];
  const fetchImpl =
    options.fetch ||
    ((url, init) => {
      fetchCalls.push({ url, init });
      return Promise.resolve({
        ok: true,
        status: 200,
        json: () => Promise.resolve({ stdout: "", stderr: "" }),
      });
    });

  const wrappedFetch = (url, init) => {
    fetchCalls.push({ url, init });
    return fetchImpl(url, init);
  };

  const windowObj = {
    location: {
      pathname: options.pathname ?? "/everyday-unsafe/example.html",
      hash: options.hash ?? "",
      href:
        options.href ??
        "https://google.github.io/comprehensive-rust/" +
          "everyday-unsafe/example.html",
      protocol: "https:",
      origin: "https://google.github.io",
    },
    performance: { now: () => Date.now() },
    ace: options.ace,
  };

  const context = {
    window: windowObj,
    document,
    HTMLTemplateElement,
    CustomEvent,
    URL,
    AbortController,
    AbortSignal,
    MutationObserver: class {
      observe() {}
    },
    fetch: wrappedFetch,
    setTimeout: timers.setTimeout,
    clearTimeout: timers.clearTimeout,
  };

  if (options.includePlaygroundText !== false) {
    context.playground_text = (pre) => {
      const code = pre.querySelector("code");
      return code ? code.textContent : "";
    };
  }

  vm.createContext(context);
  return { document, timers, fetchCalls, context, window: windowObj };
}

test("makeButton sets type=button, clones <template> without innerHTML", () => {
  // 1. Valid <template> cloning without innerHTML
  const env1 = createMiriEnv();
  const { pre } = createPlayground(env1.document);
  const bugTpl = addTemplate(env1.document, "fa-bug", "svg");
  addTemplate(env1.document, "fa-gauge-high", "svg");

  vm.runInContext(miriSource, env1.context);

  const miriBtn = pre.querySelector(".miri-button");
  const releaseBtn = pre.querySelector(".release-button");
  assert.ok(miriBtn);
  assert.ok(releaseBtn);
  assert.equal(miriBtn.type, "button");
  assert.equal(releaseBtn.type, "button");
  assert.equal(miriBtn.innerHTMLWrites, 0);
  assert.equal(releaseBtn.innerHTMLWrites, 0);
  assert.equal(miriBtn.children.length, 1);
  assert.equal(miriBtn.children[0].tagName, "SVG");
  assert.notEqual(miriBtn.children[0], bugTpl.content.children[0]);

  // 2. Missing template and shadowed non-<template> fall back to textContent
  const env2 = createMiriEnv();
  // Earlier non-<template> element with id="fa-bug" and spoofed .content
  const shadower = env2.document.createElement("div");
  shadower.id = "fa-bug";
  shadower._rawInnerHTML = '<img src=x onerror="alert(1)">';
  shadower.content = new DocumentFragment();
  shadower.content.append(env2.document.createElement("script"));
  env2.document.body.append(shadower);
  // Real template later in document (shadowed by earlier div)
  addTemplate(env2.document, "fa-bug", "svg");
  // Note: fa-gauge-high is completely missing
  const { pre: pre2 } = createPlayground(env2.document);

  // Verify fallback preserves HTML metacharacters as plain text
  const metacharTitle = 'Run <opt> & "fast"';
  const patchedSource = miriSource.replace(
    '"Run with optimizations"',
    JSON.stringify(metacharTitle),
  );
  vm.runInContext(patchedSource, env2.context);

  const shadowedBtn = pre2.querySelector(".miri-button");
  const missingTplBtn = pre2.querySelector(".release-button");
  assert.equal(shadowedBtn.type, "button");
  assert.equal(shadowedBtn.children.length, 0);
  assert.equal(shadowedBtn.innerHTMLWrites, 0);
  assert.equal(shadowedBtn.textContent, "Run with Miri (Tree Borrows)");

  assert.equal(missingTplBtn.type, "button");
  assert.equal(missingTplBtn.children.length, 0);
  assert.equal(missingTplBtn.innerHTMLWrites, 0);
  assert.equal(missingTplBtn.textContent, metacharTitle);
});

test("fetchWithTimeout sets omit/no-referrer, AbortSignal, timers, HTTP 502", async () => {
  // 1. Success path: credentials, referrerPolicy, signal, timer, exact URLs
  let nextResponse = () =>
    Promise.resolve({
      ok: true,
      status: 200,
      json: () => Promise.resolve({ stdout: "ok\n", stderr: "" }),
    });
  const env = createMiriEnv({
    fetch: (url, init) => nextResponse(url, init),
  });
  const { pre } = createPlayground(env.document);
  vm.runInContext(miriSource, env.context);

  const miriBtn = pre.querySelector(".miri-button");
  const releaseBtn = pre.querySelector(".release-button");

  miriBtn.click();
  await flushMicrotasks();

  assert.equal(env.fetchCalls.length, 1);
  assert.equal(env.fetchCalls[0].url, "https://play.rust-lang.org/miri");
  assert.equal(env.fetchCalls[0].init.credentials, "omit");
  assert.equal(env.fetchCalls[0].init.referrerPolicy, "no-referrer");
  assert.ok(env.fetchCalls[0].init.signal instanceof AbortSignal);
  assert.equal(env.fetchCalls[0].init.signal.aborted, false);
  assert.equal(env.timers.timers.get(1).cleared, true);

  releaseBtn.click();
  await flushMicrotasks();

  assert.equal(env.fetchCalls.length, 2);
  assert.equal(env.fetchCalls[1].url, "https://play.rust-lang.org/execute");
  assert.equal(env.fetchCalls[1].init.credentials, "omit");
  assert.equal(env.fetchCalls[1].init.referrerPolicy, "no-referrer");
  assert.equal(env.timers.timers.get(2).cleared, true);

  // 2. HTTP 502 error removes result-no-output and clears timer
  const stdoutEl = pre.querySelector(".result.stdout");
  stdoutEl.classList.add("result-no-output");
  nextResponse = () =>
    Promise.resolve({
      ok: false,
      status: 502,
      json: () => Promise.resolve({}),
    });

  miriBtn.click();
  await flushMicrotasks();

  assert.equal(stdoutEl.textContent, "Playground Communication: HTTP 502");
  assert.equal(stdoutEl.classList.contains("result-no-output"), false);
  assert.equal(env.timers.timers.get(3).cleared, true);

  // 3. Timeout aborts AbortSignal and surfaces timeout message
  const pending = createDeferred();
  nextResponse = (_url, init) => {
    init.signal.addEventListener("abort", () => {
      pending.reject(new Error("aborted"));
    });
    return pending.promise;
  };
  stdoutEl.classList.add("result-no-output");

  miriBtn.click();
  const timeoutCall = env.fetchCalls[3];
  assert.equal(timeoutCall.init.signal.aborted, false);
  env.timers.triggerAll();
  await flushMicrotasks();

  assert.equal(timeoutCall.init.signal.aborted, true);
  assert.equal(stdoutEl.textContent, "Playground Communication: timeout");
  assert.equal(stdoutEl.classList.contains("result-no-output"), false);
  assert.equal(env.timers.timers.get(4).cleared, true);
});

test("malformed JSON responses are handled cleanly without throwing", async () => {
  const cases = [
    {
      payload: null,
      expectedStdout: "Playground Communication: Invalid playground response",
      expectNoOutputClass: false,
    },
    {
      payload: {},
      expectedStdout: "No output",
      expectNoOutputClass: true,
    },
    {
      payload: { error: { bad: 1 } },
      expectedStdout: "No output",
      expectNoOutputClass: true,
    },
    {
      payload: { stdout: 123, stderr: null },
      expectedStdout: "No output",
      expectNoOutputClass: true,
    },
  ];

  for (const tc of cases) {
    const env = createMiriEnv({
      fetch: () =>
        Promise.resolve({
          ok: true,
          status: 200,
          json: () => Promise.resolve(tc.payload),
        }),
    });
    const { pre } = createPlayground(env.document);
    vm.runInContext(miriSource, env.context);

    pre.querySelector(".miri-button").click();
    await flushMicrotasks();

    const stdout = pre.querySelector(".result.stdout");
    const stderr = pre.querySelector(".result.stderr");
    assert.equal(stdout.textContent, tc.expectedStdout);
    assert.equal(
      stdout.classList.contains("result-no-output"),
      tc.expectNoOutputClass,
    );
    assert.equal(stderr.classList.contains("hidden"), true);
    assert.equal(stdout.innerTextWrites, 0);
    assert.equal(stderr.innerTextWrites, 0);
  }
});

test("stderr regex stays linear (< 50ms) and trims Cargo/Miri header", async () => {
  const adversarial =
    "  Compiling" + " Finished".repeat(2000) + " Running".repeat(2000);
  const normal =
    "   Compiling playground v0.0.1 (/playground)\n" +
    "    Finished `dev` profile [unoptimized + debuginfo] " +
    "target(s) in 0.25s\n" +
    "     Running `/playground/bin/cargo-miri runner " +
    "target/miri/playground`\n" +
    "error: Undefined Behavior: dangling pointer\n";

  let currentStderr = adversarial;
  const env = createMiriEnv({
    fetch: () =>
      Promise.resolve({
        ok: true,
        status: 200,
        json: () => Promise.resolve({ stdout: "", stderr: currentStderr }),
      }),
  });
  const { pre } = createPlayground(env.document);
  vm.runInContext(miriSource, env.context);
  const miriBtn = pre.querySelector(".miri-button");

  const start = performance.now();
  miriBtn.click();
  await flushMicrotasks();
  const elapsedMs = performance.now() - start;

  assert.ok(
    elapsedMs < 50,
    `Adversarial stderr took ${elapsedMs.toFixed(2)}ms (expected < 50ms)`,
  );
  const stderr = pre.querySelector(".result.stderr");
  assert.equal(stderr.textContent, adversarial);
  assert.equal(stderr.classList.contains("hidden"), false);

  currentStderr = normal;
  miriBtn.click();
  await flushMicrotasks();
  assert.equal(
    stderr.textContent,
    "error: Undefined Behavior: dangling pointer\n",
  );
});

test("Miri hints appear only for /miri and not for /execute", async () => {
  let stderrPayload = "";
  const env = createMiriEnv({
    fetch: () =>
      Promise.resolve({
        ok: true,
        status: 200,
        json: () => Promise.resolve({ stdout: "", stderr: stderrPayload }),
      }),
  });
  const { pre } = createPlayground(env.document);
  vm.runInContext(miriSource, env.context);

  const miriBtn = pre.querySelector(".miri-button");
  const releaseBtn = pre.querySelector(".release-button");

  // Memory leak hint
  stderrPayload = "error: memory leaked: 16 bytes";
  miriBtn.click();
  await flushMicrotasks();
  assert.ok(
    pre
      .querySelector(".result.stderr")
      .textContent.startsWith(
        "Remember: Leaking is not UB. Sound code can leak.\n\n",
      ),
  );

  releaseBtn.click();
  await flushMicrotasks();
  assert.equal(pre.querySelector(".result.stderr").textContent, stderrPayload);

  // Foreign function hint
  stderrPayload =
    "error: unsupported operation: can't call foreign function `puts`";
  miriBtn.click();
  await flushMicrotasks();
  assert.ok(
    pre
      .querySelector(".result.stderr")
      .textContent.startsWith(
        "Miri can't run C code, so it can't check this call.\n\n",
      ),
  );

  releaseBtn.click();
  await flushMicrotasks();
  assert.equal(pre.querySelector(".result.stderr").textContent, stderrPayload);
});

test("superseded slow /miri request is aborted and ignored", async () => {
  const slowMiri = createDeferred();
  const fastExec = createDeferred();
  let callIndex = 0;

  const env = createMiriEnv({
    fetch: () => {
      callIndex += 1;
      return callIndex === 1 ? slowMiri.promise : fastExec.promise;
    },
  });
  const { pre, playButton } = createPlayground(env.document);
  let playClicked = 0;
  playButton.addEventListener("click", () => {
    playClicked += 1;
    const stdout = pre.querySelector(".result.stdout");
    if (stdout) {
      stdout.textContent = "book.js play output";
    }
  });

  vm.runInContext(miriSource, env.context);
  const miriBtn = pre.querySelector(".miri-button");
  const releaseBtn = pre.querySelector(".release-button");

  // 1. Slow /miri superseded by fast /execute
  miriBtn.click();
  const firstSignal = env.fetchCalls[0].init.signal;
  assert.equal(firstSignal.aborted, false);

  releaseBtn.click();
  assert.equal(firstSignal.aborted, true);

  fastExec.resolve({
    ok: true,
    status: 200,
    json: () =>
      Promise.resolve({ stdout: "fast release output\n", stderr: "" }),
  });
  await flushMicrotasks();

  const stdout = pre.querySelector(".result.stdout");
  assert.equal(stdout.textContent, "fast release output\n");

  // Late slow /miri resolution must not overwrite fast /execute output
  slowMiri.resolve({
    ok: true,
    status: 200,
    json: () =>
      Promise.resolve({ stdout: "stale miri output\n", stderr: "stale err" }),
  });
  await flushMicrotasks();
  assert.equal(stdout.textContent, "fast release output\n");
  assert.equal(
    pre.querySelector(".result.stderr").classList.contains("hidden"),
    true,
  );

  // 2. Clicking .play-button aborts pending /miri without swallowing click
  const pendingMiri2 = createDeferred();
  callIndex = 0;
  env.context.fetch = (url, init) => {
    env.fetchCalls.push({ url, init });
    return pendingMiri2.promise;
  };

  miriBtn.click();
  const miri2Signal = env.fetchCalls[env.fetchCalls.length - 1].init.signal;
  assert.equal(miri2Signal.aborted, false);

  playButton.click();
  assert.equal(playClicked, 1);
  assert.equal(miri2Signal.aborted, true);
  assert.equal(stdout.textContent, "book.js play output");

  pendingMiri2.resolve({
    ok: true,
    status: 200,
    json: () => Promise.resolve({ stdout: "should be ignored", stderr: "" }),
  });
  await flushMicrotasks();
  assert.equal(stdout.textContent, "book.js play output");
});

test("missing <code>, playground_text, and #speaker-notes-open do not throw", () => {
  // Missing <code> inside .playground
  const env1 = createMiriEnv();
  const { pre: noCodePre } = createPlayground(env1.document, {
    withCode: false,
  });
  assert.doesNotThrow(() => vm.runInContext(miriSource, env1.context));
  assert.equal(noCodePre.querySelector(".miri-button"), null);
  assert.equal(noCodePre.querySelector(".release-button"), null);

  // Missing playground_text global
  const env2 = createMiriEnv({ includePlaygroundText: false });
  const { pre: noHelperPre } = createPlayground(env2.document);
  assert.doesNotThrow(() => vm.runInContext(miriSource, env2.context));
  assert.doesNotThrow(() => noHelperPre.querySelector(".miri-button").click());
  assert.doesNotThrow(() =>
    noHelperPre.querySelector(".release-button").click(),
  );
  assert.equal(env2.fetchCalls.length, 0);

  // #speaker-notes-open early-returns
  const env3 = createMiriEnv({ hash: "#speaker-notes-open" });
  const { pre: notesPre } = createPlayground(env3.document);
  assert.doesNotThrow(() => vm.runInContext(miriSource, env3.context));
  assert.equal(notesPre.querySelector(".miri-button"), null);
  assert.equal(notesPre.querySelector(".release-button"), null);
});

test("stdout with <script> and newlines uses textContent with zero child nodes", async () => {
  const payload = "<script>alert(1)</script>\nline 2\nline 3";
  const env = createMiriEnv({
    fetch: () =>
      Promise.resolve({
        ok: true,
        status: 200,
        json: () => Promise.resolve({ stdout: payload, stderr: "" }),
      }),
  });
  const { pre } = createPlayground(env.document);
  vm.runInContext(miriSource, env.context);

  pre.querySelector(".miri-button").click();
  await flushMicrotasks();

  const stdout = pre.querySelector(".result.stdout");
  assert.equal(stdout.textContent, payload);
  assert.equal(stdout.children.length, 0);
  assert.equal(stdout.innerTextWrites, 0);
  assert.equal(stdout.innerHTMLWrites, 0);
  assert.equal(stdout.classList.contains("result-no-output"), false);
});

test("book.js run_rust_code clears result-no-output and ignores stale responses", async () => {
  const document = new FakeDocument();
  const timers = createFakeTimers();
  const pre = document.createElement("pre");
  pre.className = "playground";
  const code = document.createElement("code");
  code.className = "language-rust";
  code.textContent = "fn main() {}";
  pre.append(code);
  document.body.append(pre);
  addTemplate(document, "fa-play", "svg");

  const req1 = createDeferred();
  const req2 = createDeferred();
  const req3 = createDeferred();
  const executeCalls = [];

  const fetchMock = (url, init) => {
    if (url.endsWith("/meta/crates")) {
      return Promise.resolve({
        ok: true,
        status: 200,
        json: () => Promise.resolve({ crates: [] }),
      });
    }
    executeCalls.push({ url, init });
    if (executeCalls.length === 1) return req1.promise;
    if (executeCalls.length === 2) return req2.promise;
    return req3.promise;
  };

  const windowObj = {
    location: {
      href: "https://google.github.io/comprehensive-rust/index.html",
      protocol: "https:",
      origin: "https://google.github.io",
    },
    performance: { now: () => 1000 },
    playground_copyable: false,
  };

  const context = {
    window: windowObj,
    document,
    HTMLTemplateElement,
    CustomEvent,
    URL,
    AbortController,
    AbortSignal,
    fetch: fetchMock,
    setTimeout: timers.setTimeout,
    clearTimeout: timers.clearTimeout,
    hljs: { configure() {}, highlightBlock() {} },
  };
  vm.createContext(context);
  vm.runInContext(bookCodeSnippetsSource, context);
  await flushMicrotasks();

  const playButton = pre.querySelector(".play-button");
  assert.ok(playButton);

  // Start slow request 1 and verify Running... clears result-no-output
  playButton.click();
  const stdout = pre.querySelector(".result.stdout");
  assert.equal(stdout.textContent, "Running...");
  assert.equal(stdout.classList.contains("result-no-output"), false);

  // Supersede with request 2 after simulating a prior result-no-output state
  stdout.classList.add("result-no-output");
  playButton.click();
  assert.equal(executeCalls.length, 2);
  assert.equal(executeCalls[0].init.signal.aborted, true);
  assert.equal(stdout.classList.contains("result-no-output"), false);

  // Fast request 2 resolves with empty stdout -> sets result-no-output
  req2.resolve({
    ok: true,
    status: 200,
    json: () => Promise.resolve({ stdout: "", stderr: "" }),
  });
  await flushMicrotasks();
  assert.equal(stdout.textContent, "No output");
  assert.equal(stdout.classList.contains("result-no-output"), true);

  // Late resolution of superseded request 1 must NOT overwrite request 2
  req1.resolve({
    ok: true,
    status: 200,
    json: () => Promise.resolve({ stdout: "stale book output", stderr: "" }),
  });
  await flushMicrotasks();
  assert.equal(stdout.textContent, "No output");
  assert.equal(stdout.classList.contains("result-no-output"), true);

  // Request 3 fails -> catch removes result-no-output
  playButton.click();
  stdout.classList.add("result-no-output");
  req3.reject(new Error("boom"));
  await flushMicrotasks();
  assert.equal(stdout.textContent, "Playground Communication: boom");
  assert.equal(stdout.classList.contains("result-no-output"), false);
});

test("book.js and miri.js cancel each other bidirectionally (incl. Ctrl-Enter)", async () => {
  const document = new FakeDocument();
  const timers = createFakeTimers();
  const pre = document.createElement("pre");
  pre.className = "playground";
  const code = document.createElement("code");
  code.className = "language-rust editable";
  code.textContent = "fn main() {}";
  pre.append(code);
  document.body.append(pre);
  addTemplate(document, "fa-play", "svg");
  addTemplate(document, "fa-bug", "svg");
  addTemplate(document, "fa-gauge-high", "svg");

  const aceCommands = new Map();
  const ace = {
    edit() {
      return {
        originalCode: "fn main() {}",
        getValue: () => "fn main() {}",
        addEventListener() {},
        setTheme() {},
        getSession() {
          return { setMode() {} };
        },
        setOptions() {},
        $blockScrolling: Infinity,
        commands: {
          addCommand(cmd) {
            aceCommands.set(cmd.name, cmd.exec);
          },
        },
      };
    },
  };

  const requests = [];
  const fetchMock = (url, init) => {
    if (url.endsWith("/meta/crates")) {
      return Promise.resolve({
        ok: true,
        status: 200,
        json: () => Promise.resolve({ crates: [] }),
      });
    }
    const deferred = createDeferred();
    requests.push({ url, init, deferred });
    return deferred.promise;
  };

  const windowObj = {
    location: {
      pathname: "/everyday-unsafe/example.html",
      hash: "",
      href:
        "https://google.github.io/comprehensive-rust/" +
        "everyday-unsafe/example.html",
      protocol: "https:",
      origin: "https://google.github.io",
    },
    performance: { now: () => 1000 },
    playground_copyable: false,
    ace,
  };

  const context = {
    window: windowObj,
    document,
    HTMLTemplateElement,
    CustomEvent,
    URL,
    AbortController,
    AbortSignal,
    MutationObserver: class {
      observe() {}
    },
    fetch: fetchMock,
    setTimeout: timers.setTimeout,
    clearTimeout: timers.clearTimeout,
    hljs: { configure() {}, highlightBlock() {} },
  };
  vm.createContext(context);
  vm.runInContext(bookCodeSnippetsSource, context);
  vm.runInContext(miriSource, context);
  await flushMicrotasks();

  const playButton = pre.querySelector(".play-button");
  const miriButton = pre.querySelector(".miri-button");
  assert.ok(playButton);
  assert.ok(miriButton);
  assert.ok(aceCommands.has("run"));

  // 1. book.js slow /execute superseded by miri.js click
  playButton.click();
  assert.equal(requests.length, 1);
  const bookReq = requests[0];
  assert.equal(bookReq.init.signal.aborted, false);

  miriButton.click();
  assert.equal(requests.length, 2);
  const miriReq1 = requests[1];
  assert.equal(bookReq.init.signal.aborted, true);
  assert.equal(miriReq1.init.signal.aborted, false);

  miriReq1.deferred.resolve({
    ok: true,
    status: 200,
    json: () => Promise.resolve({ stdout: "miri won", stderr: "" }),
  });
  await flushMicrotasks();
  const stdout = pre.querySelector(".result.stdout");
  assert.equal(stdout.textContent, "miri won");

  bookReq.deferred.resolve({
    ok: true,
    status: 200,
    json: () => Promise.resolve({ stdout: "stale book", stderr: "" }),
  });
  await flushMicrotasks();
  assert.equal(stdout.textContent, "miri won");

  // 2. miri.js slow /miri superseded by book.js Ctrl-Enter (no button click)
  miriButton.click();
  assert.equal(requests.length, 3);
  const miriReq2 = requests[2];
  assert.equal(miriReq2.init.signal.aborted, false);

  aceCommands.get("run")();
  assert.equal(requests.length, 4);
  const bookReq2 = requests[3];
  assert.equal(miriReq2.init.signal.aborted, true);
  assert.equal(bookReq2.init.signal.aborted, false);

  bookReq2.deferred.resolve({
    ok: true,
    status: 200,
    json: () => Promise.resolve({ stdout: "ctrl-enter won", stderr: "" }),
  });
  await flushMicrotasks();
  assert.equal(stdout.textContent, "ctrl-enter won");

  miriReq2.deferred.resolve({
    ok: true,
    status: 200,
    json: () => Promise.resolve({ stdout: "stale miri", stderr: "" }),
  });
  await flushMicrotasks();
  assert.equal(stdout.textContent, "ctrl-enter won");
});

test("save-playgrounds.js only edits editable blocks and preserves indices", () => {
  const document = new FakeDocument();
  const { code: nonEditable } = createPlayground(document, {
    codeText: "fn readonly() {}",
    codeClasses: "language-rust",
  });
  const { code: editable0 } = createPlayground(document, {
    codeText: "fn first() {}",
    codeClasses: "editable",
  });
  createPlayground(document, { withCode: false });
  const { code: editable1 } = createPlayground(document, {
    codeText: "fn second() {}",
    codeClasses: "editable",
  });

  const aceValues = new Map([
    [editable0, "fn first_initial() {}"],
    [editable1, "fn second_initial() {}"],
  ]);
  const aceEditCalls = [];
  const ace = {
    edit(codeBlock) {
      aceEditCalls.push(codeBlock);
      assert.equal(
        codeBlock.classList.contains("editable"),
        true,
        "window.ace.edit must not be called on non-editable code blocks",
      );
      return {
        getValue: () => aceValues.get(codeBlock),
        setValue: (v) => aceValues.set(codeBlock, v),
        clearSelection() {},
      };
    },
  };

  const storage = new Map();
  const pageUrl = "https://google.github.io/comprehensive-rust/page.html";
  storage.set(
    `${pageUrl}₹code`,
    JSON.stringify(["fn restored_0() {}", "fn restored_1() {}"]),
  );

  const localStorage = {
    get length() {
      return storage.size;
    },
    key: (idx) => Array.from(storage.keys())[idx] ?? null,
    getItem: (k) => (storage.has(k) ? storage.get(k) : null),
    setItem: (k, v) => storage.set(k, String(v)),
    removeItem: (k) => storage.delete(k),
  };

  const listeners = new Map();
  const windowObj = {
    location: { href: pageUrl },
    ace,
  };
  const context = {
    window: windowObj,
    document,
    localStorage,
    addEventListener(type, fn) {
      listeners.set(type, fn);
    },
  };
  vm.createContext(context);
  vm.runInContext(savePlaygroundsSource, context);

  // Restore should touch only editable0 and editable1, with zero index skew
  assert.equal(aceValues.get(editable0), "fn restored_0() {}");
  assert.equal(aceValues.get(editable1), "fn restored_1() {}");
  assert.deepEqual(aceEditCalls, [editable0, editable1]);
  assert.equal(aceEditCalls.includes(nonEditable), false);

  // Update values and fire pagehide -> saves only editable blocks
  aceValues.set(editable0, "fn saved_0() {}");
  aceValues.set(editable1, "fn saved_1() {}");
  aceEditCalls.length = 0;

  listeners.get("pagehide")();
  assert.deepEqual(aceEditCalls, [editable0, editable1]);
  assert.deepEqual(JSON.parse(storage.get(`${pageUrl}₹code`)), [
    "fn saved_0() {}",
    "fn saved_1() {}",
  ]);
});
