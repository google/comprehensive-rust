(function savePlaygrounds() {
  function setCodeToPlayground() {
    let codes = null;
    try {
      codes = JSON.parse(localStorage.getItem(`${window.location.href}₹code`));
    } catch {
      return;
    }
    if (Array.isArray(codes) && window.ace) {
      let i = 0;
      Array.from(document.querySelectorAll(".playground")).forEach(
        function (pre_block) {
          let code_block = pre_block.querySelector("code");
          if (!code_block || !code_block.classList.contains("editable")) {
            return;
          }
          if (
            Object.prototype.hasOwnProperty.call(codes, i) &&
            typeof codes[i] === "string"
          ) {
            let editor = window.ace.edit(code_block);
            editor.setValue(codes[i]);
            editor.clearSelection();
          }
          i += 1;
        },
      );
    }
  }
  function getCodeFromPlayground() {
    if (!window.ace) {
      return;
    }
    let codes = [];
    Array.from(document.querySelectorAll(".playground")).forEach(
      function (pre_block) {
        let code_block = pre_block.querySelector("code");
        if (code_block && code_block.classList.contains("editable")) {
          let editor = window.ace.edit(code_block);
          let code = editor.getValue();
          codes.push(code);
        }
      },
    );
    try {
      localStorage.setItem(
        `${window.location.href}₹code`,
        JSON.stringify(codes),
      );
    } catch {
      // Ignore storage quota / privacy mode errors.
    }
  }
  setCodeToPlayground();
  addEventListener("pagehide", getCodeFromPlayground);
})();

function resetPlaygroundsClicked() {
  try {
    let keys = [];
    for (let i = 0, len = localStorage.length; i < len; i++) {
      let key = localStorage.key(i);
      if (key && key.includes("₹code")) {
        keys.push(key);
      }
    }
    for (let j = 0; j < keys.length; j++) {
      localStorage.removeItem(keys[j]);
    }
  } catch {
    // Ignore storage access errors.
  }
}
window.resetPlaygroundsClicked = resetPlaygroundsClicked;
