"use strict";
/* Keyboard layouts for the key pitch editor: ANSI or ISO, in 60 %, 75 %, 80 % (TKL) and 100 % (full size).
   Every key is { code, label, x, y, w, h } in key units (1 unit = a normal letter key).
   `code` is the browser-style key code that Thock's key detection uses (KeyboardEvent.code). */
(function (root) {
  const LABELS = {
    Backquote: "`", Minus: "-", Equal: "=", BracketLeft: "[", BracketRight: "]", Backslash: "\\",
    Semicolon: ";", Quote: "'", Comma: ",", Period: ".", Slash: "/", IntlBackslash: "<",
    Backspace: "Back", Tab: "Tab", CapsLock: "Caps", Enter: "Enter", ShiftLeft: "Shift", ShiftRight: "Shift",
    ControlLeft: "Ctrl", ControlRight: "Ctrl", MetaLeft: "Win", MetaRight: "Win", AltLeft: "Alt", AltRight: "Alt Gr",
    ContextMenu: "Menu", Space: "", Escape: "Esc", PrintScreen: "PrtSc", ScrollLock: "ScrLk", Pause: "Pause",
    Insert: "Ins", Delete: "Del", Home: "Home", End: "End", PageUp: "PgUp", PageDown: "PgDn",
    ArrowLeft: "←", ArrowRight: "→", ArrowUp: "↑", ArrowDown: "↓",
    NumLock: "Num", NumpadDivide: "/", NumpadMultiply: "*", NumpadSubtract: "-", NumpadAdd: "+",
    NumpadEnter: "Enter", NumpadDecimal: ".",
  };
  // keys that exist on the keyboard but that Thock cannot detect (no sound, no pitch)
  const DEAD = new Set(["ContextMenu"]);

  function label(code) {
    if (code in LABELS) return LABELS[code];
    if (/^Key[A-Z]$/.test(code)) return code.slice(3);
    if (/^Digit\d$/.test(code)) return code.slice(5);
    if (/^Numpad\d$/.test(code)) return code.slice(6);
    return code; // F1..F12
  }

  const key = (code, x, y, w = 1, h = 1) => ({ code, label: label(code), x, y, w, h, dead: DEAD.has(code) || undefined });

  /** A row of keys from left to right: items are "Code" (width 1) or ["Code", width]. */
  function row(keys, y, x, items) {
    for (const it of items) {
      const [code, w] = Array.isArray(it) ? it : [it, 1];
      keys.push(key(code, x, y, w));
      x += w;
    }
    return x;
  }

  const LETTERS_1 = ["KeyQ", "KeyW", "KeyE", "KeyR", "KeyT", "KeyY", "KeyU", "KeyI", "KeyO", "KeyP"];
  const LETTERS_2 = ["KeyA", "KeyS", "KeyD", "KeyF", "KeyG", "KeyH", "KeyJ", "KeyK", "KeyL"];
  const LETTERS_3 = ["KeyZ", "KeyX", "KeyC", "KeyV", "KeyB", "KeyN", "KeyM"];
  const DIGITS = ["Digit1", "Digit2", "Digit3", "Digit4", "Digit5", "Digit6", "Digit7", "Digit8", "Digit9", "Digit0"];

  /** The main block: 15 units wide, 5 rows. */
  function mainBlock(keys, iso, y0, o) {
    row(keys, y0, 0, [o.esc ? "Escape" : "Backquote", ...DIGITS, "Minus", "Equal", ["Backspace", 2]]);
    row(keys, y0 + 1, 0, [["Tab", 1.5], ...LETTERS_1, "BracketLeft", "BracketRight", ...(iso ? [] : [["Backslash", 1.5]])]);
    row(keys, y0 + 2, 0, [["CapsLock", 1.75], ...LETTERS_2, "Semicolon", "Quote", ...(iso ? ["Backslash"] : [["Enter", 2.25]])]);
    if (iso) {
      // the ISO Enter key is an L shape: drawn as two parts that belong to the same key
      keys.push(key("Enter", 13.5, y0 + 1, 1.5, 1));
      const low = key("Enter", 13.75, y0 + 2, 1.25, 1);
      low.label = "";
      low.part = true;
      keys.push(low);
    }
    row(keys, y0 + 3, 0, [
      ...(iso ? [["ShiftLeft", 1.25], "IntlBackslash"] : [["ShiftLeft", 2.25]]),
      ...LETTERS_3, "Comma", "Period", "Slash", ["ShiftRight", o.shiftRight],
    ]);
    if (o.shortBottom) {
      row(keys, y0 + 4, 0, [["ControlLeft", 1.25], ["MetaLeft", 1.25], ["AltLeft", 1.25], ["Space", 6.25], "AltRight", "ControlRight"]);
    } else {
      row(keys, y0 + 4, 0, [["ControlLeft", 1.25], ["MetaLeft", 1.25], ["AltLeft", 1.25], ["Space", 6.25],
        ["AltRight", 1.25], ["MetaRight", 1.25], ["ContextMenu", 1.25], ["ControlRight", 1.25]]);
    }
  }

  function build(iso, size) {
    const keys = [];
    let width, height;
    if (size === "60") {
      mainBlock(keys, iso, 0, { esc: true, shiftRight: 2.75 });
      width = 15; height = 5;
    } else if (size === "75") {
      keys.push(key("Escape", 0, 0));
      for (let i = 1; i <= 12; i++) keys.push(key("F" + i, i, 0));
      keys.push(key("PrintScreen", 13, 0), key("Delete", 14, 0), key("Home", 15, 0));
      mainBlock(keys, iso, 1, { shiftRight: 1.75, shortBottom: true });
      keys.push(key("PageUp", 15, 1), key("PageDown", 15, 2), key("End", 15, 3));
      keys.push(key("ArrowUp", 14, 4), key("ArrowLeft", 13, 5), key("ArrowDown", 14, 5), key("ArrowRight", 15, 5));
      width = 16; height = 6;
    } else {
      // 80 % (tenkeyless) and 100 % (full size): function row on top, navigation block on the right
      keys.push(key("Escape", 0, 0));
      [[2, 1], [6.5, 5], [11, 9]].forEach(([x0, f0]) => { for (let i = 0; i < 4; i++) keys.push(key("F" + (f0 + i), x0 + i, 0)); });
      keys.push(key("PrintScreen", 15.25, 0), key("ScrollLock", 16.25, 0), key("Pause", 17.25, 0));
      mainBlock(keys, iso, 1.5, { shiftRight: 2.75 });
      ["Insert", "Home", "PageUp"].forEach((c, i) => keys.push(key(c, 15.25 + i, 1.5)));
      ["Delete", "End", "PageDown"].forEach((c, i) => keys.push(key(c, 15.25 + i, 2.5)));
      keys.push(key("ArrowUp", 16.25, 4.5), key("ArrowLeft", 15.25, 5.5), key("ArrowDown", 16.25, 5.5), key("ArrowRight", 17.25, 5.5));
      width = 18.25; height = 6.5;
      if (size === "100") {
        const nx = 18.5;
        ["NumLock", "NumpadDivide", "NumpadMultiply", "NumpadSubtract"].forEach((c, i) => keys.push(key(c, nx + i, 1.5)));
        ["Numpad7", "Numpad8", "Numpad9"].forEach((c, i) => keys.push(key(c, nx + i, 2.5)));
        keys.push(key("NumpadAdd", nx + 3, 2.5, 1, 2));
        ["Numpad4", "Numpad5", "Numpad6"].forEach((c, i) => keys.push(key(c, nx + i, 3.5)));
        ["Numpad1", "Numpad2", "Numpad3"].forEach((c, i) => keys.push(key(c, nx + i, 4.5)));
        keys.push(key("NumpadEnter", nx + 3, 4.5, 1, 2));
        keys.push(key("Numpad0", nx, 5.5, 2), key("NumpadDecimal", nx + 2, 5.5));
        width = 22.5;
      }
    }
    return { keys, width, height };
  }

  const api = {
    SIZES: ["60", "75", "80", "100"],
    TYPES: ["ansi", "iso"],
    layout: (type, size) => build(type === "iso", size),
    label,
  };
  if (typeof module !== "undefined" && module.exports) module.exports = api; else root.thockLayouts = api;
})(typeof window !== "undefined" ? window : globalThis);
