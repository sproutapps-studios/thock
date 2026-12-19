"use strict";
/* Key pitch editor: a keyboard on which every key can get its own pitch.
   Drag one key onto another to copy its sound and pitch; Ctrl+click selects several keys. */
(() => {
  const tauri = window.__TAURI__;
  const invoke = (cmd, args) => tauri.core.invoke(cmd, args);
  const $ = (id) => document.getElementById(id);
  const MAX = 12;

  let pitch = {};            // code -> semitones (only keys that are not 0)
  let sounds = {};           // code -> code whose recording it plays (current pack only)
  let selected = new Set();  // selected key codes
  let type = "iso", size = "100";
  try {
    type = localStorage.getItem("thock.kbType") || type;
    size = localStorage.getItem("thock.kbSize") || size;
  } catch (_) { /* storage can be unavailable; the defaults are fine */ }

  const get = (code) => pitch[code] || 0;
  const src = (code) => sounds[code] || code;
  const label = (c) => thockLayouts.label(c) || (c === "Space" ? "Space" : c);
  const fmt = (st) => (st > 0 ? "+" : st < 0 ? "−" : "") + Math.abs(st).toString().replace(/\.0$/, "");
  const keyEls = (code) => document.querySelectorAll(`.key[data-code="${code}"]`);

  /* ---------- drawing the keyboard ---------- */
  let layout = null, unit = 48;

  function drawBoard() {
    layout = thockLayouts.layout(type, size);
    const board = $("board");
    const availW = board.clientWidth - 8, availH = board.clientHeight - 8;
    unit = Math.max(22, Math.min(60, Math.floor(Math.min(availW / layout.width, availH / layout.height))));
    const gap = Math.max(3, Math.round(unit * 0.08));

    const kb = document.createElement("div");
    kb.className = "kb";
    kb.style.width = `${Math.round(layout.width * unit)}px`;
    kb.style.height = `${Math.round(layout.height * unit)}px`;
    for (const k of layout.keys) {
      const el = document.createElement("div");
      el.className = "key" + (k.dead ? " dead" : "");
      el.dataset.code = k.code;
      el.style.left = `${Math.round(k.x * unit) + gap / 2}px`;
      el.style.top = `${Math.round(k.y * unit) + gap / 2}px`;
      el.style.width = `${Math.round(k.w * unit) - gap}px`;
      el.style.height = `${Math.round(k.h * unit) - gap}px`;
      el.style.fontSize = `${Math.max(9, Math.round(unit * 0.27))}px`;
      if (k.label) {
        const l = document.createElement("span");
        l.className = "lbl";
        l.textContent = k.label;
        el.appendChild(l);
      }
      if (!k.part) {
        const pv = document.createElement("span");
        pv.className = "pv";
        el.appendChild(pv);
      }
      if (k.dead) el.title = "Thock cannot detect this key";
      kb.appendChild(el);
    }
    board.replaceChildren(kb);
    refreshAll();
  }

  /* ---------- showing pitch values and selection ---------- */
  function paintKey(code) {
    const st = get(code);
    for (const el of keyEls(code)) {
      el.classList.toggle("up", st > 0);
      el.classList.toggle("down", st < 0);
      el.classList.toggle("sel", selected.has(code));
      el.classList.toggle("snd", !!sounds[code]);
      if (!el.classList.contains("dead")) el.title = sounds[code] ? `Sounds like ${label(sounds[code])}` : "";
      el.style.setProperty("--t", String(0.1 + (Math.abs(st) / MAX) * 0.5));
      const pv = el.querySelector(".pv");
      if (pv) pv.textContent = st ? fmt(st) : "";
    }
  }

  function refreshAll() {
    for (const k of layout.keys) paintKey(k.code);
    updatePanel();
  }

  function updatePanel() {
    const codes = [...selected];
    const has = codes.length > 0;
    const slider = $("st");
    slider.disabled = !has;
    for (const id of ["btn-play", "btn-reset", "btn-all"]) $(id).disabled = !has;
    if (!has) {
      $("sel-name").textContent = "No key selected";
      $("sel-sub").textContent = "Click a key on the keyboard";
      slider.value = 0;
      $("st-out").textContent = "0 st";
      return;
    }
    $("sel-name").textContent = codes.length === 1 ? label(codes[0]) : `${codes.length} keys`;
    const values = codes.map(get);
    const same = values.every((v) => v === values[0]);
    if (codes.length === 1) {
      const c = codes[0];
      $("sel-sub").textContent = (get(c) ? "Custom pitch" : "Normal pitch") + (sounds[c] ? `, sound of ${label(sounds[c])}` : "");
    } else {
      $("sel-sub").textContent = same ? "Same pitch" : "Different pitches";
    }
    slider.value = same ? values[0] : 0;
    $("st-out").textContent = same ? `${fmt(values[0]) || "0"} st` : "mixed";
  }

  /* ---------- changing pitch ---------- */
  function setPitch(code, st) {
    st = Math.max(-MAX, Math.min(MAX, Math.round(st * 2) / 2));
    if (st === 0) delete pitch[code]; else pitch[code] = st;
    paintKey(code);
    invoke("set_key_pitch", { code, semitones: st });
  }

  function play(code) { invoke("preview_key", { code }); }

  /* ---------- changing sound (which recording a key plays) ---------- */
  function setSound(code, from) {
    if (!from || from === code) delete sounds[code]; else sounds[code] = from;
  }
  const saveSounds = () => invoke("set_key_sounds", { sounds });

  function select(code, additive) {
    if (additive) {
      if (selected.has(code)) selected.delete(code); else selected.add(code);
    } else {
      selected = new Set([code]);
    }
    for (const k of layout.keys) paintKey(k.code);
    updatePanel();
  }

  function flash(code) {
    for (const el of keyEls(code)) {
      el.classList.remove("flash");
      void el.offsetWidth; // restart the animation
      el.classList.add("flash");
    }
  }

  /* ---------- mouse: click to select and hear, drag to copy pitch ---------- */
  let drag = null; // { code, startX, startY, active, target }

  const keyAt = (x, y) => {
    const el = document.elementFromPoint(x, y);
    const k = el && el.closest && el.closest(".key");
    return k && !k.classList.contains("dead") ? k.dataset.code : null;
  };

  function clearDropMarks() { document.querySelectorAll(".key.drop").forEach((e) => e.classList.remove("drop")); }

  $("board").addEventListener("pointerdown", (e) => {
    const el = e.target.closest(".key");
    if (!el || el.classList.contains("dead") || e.button !== 0) return;
    drag = { code: el.dataset.code, startX: e.clientX, startY: e.clientY, active: false, target: null, additive: e.ctrlKey || e.metaKey };
  });

  window.addEventListener("pointermove", (e) => {
    if (!drag) return;
    if (!drag.active) {
      if (Math.hypot(e.clientX - drag.startX, e.clientY - drag.startY) < 6) return;
      drag.active = true;
      for (const el of keyEls(drag.code)) el.classList.add("drag-src");
      $("chip").hidden = false;
      document.body.style.cursor = "grabbing";
    }
    const chip = $("chip");
    chip.textContent = `${label(drag.code)}: ${fmt(get(drag.code)) || "0"} st`;
    chip.style.left = `${e.clientX}px`;
    chip.style.top = `${e.clientY}px`;
    const over = keyAt(e.clientX, e.clientY);
    clearDropMarks();
    drag.target = over && over !== drag.code ? over : null;
    if (drag.target) {
      // dropping on one of several selected keys fills all of them
      const group = selected.size > 1 && selected.has(drag.target) ? [...selected] : [drag.target];
      for (const c of group) for (const el of keyEls(c)) el.classList.add("drop");
    }
  });

  window.addEventListener("pointerup", () => {
    if (!drag) return;
    const d = drag;
    drag = null;
    $("chip").hidden = true;
    document.body.style.cursor = "";
    for (const el of keyEls(d.code)) el.classList.remove("drag-src");
    clearDropMarks();

    if (!d.active) { // a plain click
      select(d.code, d.additive);
      play(d.code);
      return;
    }
    if (!d.target) return;
    const value = get(d.code);
    const from = src(d.code); // a key that itself borrows a sound passes on the original
    const group = selected.size > 1 && selected.has(d.target) ? [...selected] : [d.target];
    for (const c of group) { setSound(c, from); setPitch(c, value); flash(c); }
    saveSounds();
    select(d.target, false);
    if (group.length > 1) selected = new Set(group);
    updatePanel();
    for (const c of layout.keys.map((k) => k.code)) paintKey(c);
    play(d.target);
    const what = `sound of ${label(d.code)}` + (value ? `, ${fmt(value)} st` : "");
    toast(group.length > 1 ? `Copied ${what} to ${group.length} keys` : `Copied ${what}`);
  });

  /* ---------- panel controls ---------- */
  const st = $("st");
  st.addEventListener("input", () => {
    $("st-out").textContent = `${fmt(parseFloat(st.value)) || "0"} st`;
    for (const c of selected) setPitch(c, parseFloat(st.value));
    updatePanel();
  });
  st.addEventListener("change", () => { const c = [...selected][0]; if (c) play(c); }); // let go -> hear it

  $("btn-play").addEventListener("click", () => selected.forEach(play));
  $("btn-reset").addEventListener("click", () => {
    selected.forEach((c) => { setSound(c, null); setPitch(c, 0); });
    saveSounds();
    updatePanel();
  });
  $("btn-all").addEventListener("click", () => {
    const first = [...selected][0];
    if (!first) return;
    const value = get(first);
    const from = src(first);
    const next = {};
    const nextSounds = {};
    for (const k of thockLayouts.layout("iso", "100").keys) {
      if (k.dead) continue;
      if (value !== 0) next[k.code] = value;
      if (from !== k.code) nextSounds[k.code] = from;
    }
    pitch = next;
    sounds = nextSounds;
    invoke("set_key_pitches", { pitches: next });
    saveSounds();
    refreshAll();
    toast(`All keys set to the sound of ${label(first)}` + (value ? `, ${fmt(value)} st` : ""));
    play(first);
  });
  $("btn-reset-all").addEventListener("click", () => {
    pitch = {};
    sounds = {};
    invoke("set_key_pitches", { pitches: {} });
    saveSounds();
    refreshAll();
    toast("All keys back to normal");
  });

  const variation = $("var");
  variation.addEventListener("input", () => {
    $("var-out").textContent = `${variation.value}%`;
    invoke("set_pitch", { pitch: variation.value / 100 });
  });
  variation.addEventListener("change", () => invoke("preview"));

  /* ---------- layout switches ---------- */
  function setSeg(id, value) {
    for (const b of $(id).querySelectorAll("button")) b.setAttribute("aria-checked", String(b.dataset.v === value));
  }
  function chooseLayout(nextType, nextSize) {
    type = nextType; size = nextSize;
    try { localStorage.setItem("thock.kbType", type); localStorage.setItem("thock.kbSize", size); } catch (_) { /* optional */ }
    setSeg("seg-type", type); setSeg("seg-size", size);
    drawBoard();
  }
  $("seg-type").addEventListener("click", (e) => { const b = e.target.closest("button"); if (b) chooseLayout(b.dataset.v, size); });
  $("seg-size").addEventListener("click", (e) => { const b = e.target.closest("button"); if (b) chooseLayout(type, b.dataset.v); });

  // pressing a real key selects it (the global key hook already plays its sound)
  window.addEventListener("keydown", (e) => {
    if (e.target && e.target.tagName === "INPUT") return;
    if (e.key === "Escape") { selected.clear(); refreshAll(); return; }
    // modifier keys are used for Ctrl+click selecting: pressing them must not change the selection
    if (e.ctrlKey || e.metaKey || e.altKey || ["Control", "Meta", "Alt", "Shift"].includes(e.key)) return;
    if (layout && layout.keys.some((k) => k.code === e.code && !k.dead)) { select(e.code, false); e.preventDefault(); }
  });

  window.addEventListener("resize", () => { if (layout) drawBoard(); });

  let toastTimer = null;
  function toast(msg) {
    const el = $("toast");
    el.textContent = msg;
    el.classList.add("show");
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => el.classList.remove("show"), 2200);
  }

  /* ---------- start ---------- */
  async function loadState() {
    const state = await invoke("get_state");
    pitch = { ...(state.settings.key_pitch || {}) };
    sounds = { ...((state.settings.key_sound || {})[state.current_pack_id] || {}) };
    variation.value = Math.round(state.settings.pitch_variation * 100);
    $("var-out").textContent = `${variation.value}%`;
  }

  // the sound pack may have changed in the popover: copied sounds belong to one pack
  window.addEventListener("focus", () => {
    loadState().then(() => { if (layout) refreshAll(); }).catch(() => {});
  });

  (async function start() {
    try {
      await loadState();
    } catch (e) {
      toast(`Could not load settings: ${e}`);
    }
    chooseLayout(type, size);
  })();
})();
