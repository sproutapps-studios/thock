"use strict";

const tauri = window.__TAURI__;
const invoke = (cmd, args) => tauri.core.invoke(cmd, args);
const listen = (name, fn) => tauri.event.listen(name, fn);

const $ = (id) => document.getElementById(id);
const app = $("app");

let state = null;
let hintTimer = null;

function pct(v) { return Math.round(v * 100); }

function setSliderFill(el) {
  el.style.setProperty("--v", `${el.value}%`);
}

/* "Cherry MX Blue (Clicky)" -> title "Cherry MX Blue", subtitle "Clicky" */
function splitName(pack) {
  const m = pack.name.match(/^(.*?)\s*\((.+)\)\s*$/);
  if (m) return { title: m[1], sub: m[2] };
  return { title: pack.name, sub: (pack.tags || []).slice(0, 3).join(" · ") };
}

function hueFor(id) {
  let h = 0;
  for (const c of id) h = (h * 31 + c.charCodeAt(0)) % 360;
  return h;
}

const WAVE = '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 10v4M8 6v12M12 3v18M16 7v10M20 10v4" stroke="#fff" stroke-width="2.4" stroke-linecap="round" fill="none"/></svg>';

function renderPacks() {
  const box = $("packs");
  box.textContent = "";
  for (const pack of state.packs) {
    const { title, sub } = splitName(pack);
    const selected = pack.id === state.settings.pack_id;

    const btn = document.createElement("button");
    btn.className = "pack";
    btn.setAttribute("role", "radio");
    btn.setAttribute("aria-checked", String(selected));
    btn.dataset.id = pack.id;
    btn.title = pack.description || title;

    const icon = document.createElement("span");
    icon.className = "pack-icon";
    icon.style.setProperty("--h", hueFor(pack.id));
    icon.innerHTML = WAVE;

    const text = document.createElement("span");
    text.className = "pack-text";
    const name = document.createElement("span");
    name.className = "pack-name";
    name.textContent = title;
    if (!pack.builtin) {
      const badge = document.createElement("span");
      badge.className = "badge";
      badge.textContent = "Yours";
      name.appendChild(badge);
    }
    const subEl = document.createElement("span");
    subEl.className = "pack-sub";
    subEl.textContent = sub;
    text.append(name, subEl);

    const check = document.createElement("span");
    check.className = "pack-check";

    btn.append(icon, text, check);
    btn.addEventListener("click", () => choosePack(pack.id));
    box.appendChild(btn);
  }
}

function render() {
  const s = state.settings;
  $("version").textContent = `v${state.version}`;
  $("hotkey").textContent = `${state.hotkey} turns the sound on or off`;

  const power = $("power");
  power.setAttribute("aria-checked", String(s.enabled));
  app.classList.toggle("off", !s.enabled);
  app.classList.toggle("solid", !state.vibrancy);

  const volume = $("volume");
  volume.value = pct(s.volume);
  $("volume-out").textContent = `${volume.value}%`;
  setSliderFill(volume);

  const pitch = $("pitch");
  pitch.value = pct(s.pitch_variation);
  $("pitch-out").textContent = `${pitch.value}%`;
  setSliderFill(pitch);

  $("login").setAttribute("aria-checked", String(s.launch_at_login));
  renderPacks();
}

async function refresh() {
  try {
    state = await invoke("get_state");
    render();
  } catch (e) {
    toast(`Could not load settings: ${e}`);
  }
}

async function choosePack(id) {
  if (state.settings.pack_id === id) {
    invoke("preview");
    return;
  }
  try {
    await invoke("set_pack", { id });
    state.settings.pack_id = id;
    renderPacks();
    // give the audio thread a moment to load the pack, then play a short demo
    setTimeout(() => invoke("preview"), 120);
  } catch (e) {
    toast(String(e));
  }
}

let toastTimer = null;
function toast(msg) {
  const el = $("toast");
  el.textContent = msg;
  el.classList.add("show");
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => el.classList.remove("show"), 4200);
}

function pressKey(label) {
  const cap = $("keycap");
  $("keycap-label").textContent = label;
  cap.classList.add("press");
  setTimeout(() => cap.classList.remove("press"), 90);
  $("live-hint").textContent = state && !state.settings.enabled ? "Sound is off" : "Sounds good";
  clearTimeout(hintTimer);
  hintTimer = setTimeout(() => {
    $("live-hint").textContent = "Type anywhere to hear it";
  }, 2500);
}

function bind() {
  $("power").addEventListener("click", async () => {
    const next = !state.settings.enabled;
    state.settings.enabled = next;
    render();
    await invoke("set_enabled", { enabled: next });
  });

  for (const [id, out, cmd, key, arg] of [
    ["volume", "volume-out", "set_volume", "volume", "volume"],
    ["pitch", "pitch-out", "set_pitch", "pitch_variation", "pitch"],
  ]) {
    const el = $(id);
    el.addEventListener("input", () => {
      setSliderFill(el);
      $(out).textContent = `${el.value}%`;
      state.settings[key] = el.value / 100;
      invoke(cmd, { [arg]: el.value / 100 });
    });
    // let go of the slider -> play the demo so the new level can be heard
    el.addEventListener("change", () => invoke("preview"));
  }

  $("login").addEventListener("click", async () => {
    const next = !state.settings.launch_at_login;
    try {
      await invoke("set_launch_at_login", { enabled: next });
      state.settings.launch_at_login = next;
      $("login").setAttribute("aria-checked", String(next));
    } catch (e) {
      toast(`Could not change launch at login: ${e}`);
    }
  });

  $("test").addEventListener("click", () => invoke("preview"));
  $("folder").addEventListener("click", async () => {
    try {
      await invoke("open_packs_folder");
      toast("Put a sound pack folder in here, then reopen Thock's window.");
    } catch (e) {
      toast(`Could not open the folder: ${e}`);
    }
  });
  $("quit").addEventListener("click", () => invoke("quit_app"));

  window.addEventListener("keydown", (e) => {
    if (e.key === "Escape") invoke("hide_window");
  });
}

async function start() {
  bind();
  await refresh();
  requestAnimationFrame(() => app.classList.add("ready"));

  listen("keypress", (e) => pressKey(String(e.payload)));
  listen("state-changed", refresh);
  listen("pack-error", (e) => toast(`Sound pack problem: ${e.payload}`));
  listen("popover-open", async () => {
    // pick up packs the user added while the window was closed, and replay the opening animation
    app.classList.remove("ready");
    if (window.thockEditor) window.thockEditor.reset();
    await invoke("reload_packs");
    await refresh();
    requestAnimationFrame(() => app.classList.add("ready"));
  });
}

start();
