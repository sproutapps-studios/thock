"use strict";
/* The "My sounds" screen: record or upload a sound and give it to one key or to all keys.
   Audio is decoded and cleaned up here (the browser can read wav, mp3, ogg, m4a...),
   then sent to the app as a small WAV file. */
(() => {
  const ed = $("editor");
  const MAX_SECONDS = 1.0; // a key click is short; longer recordings are cut here
  const MIC_LIMIT_MS = 4000;

  let mode = "key"; // "key" | "all"
  let keyCode = null;
  let capturing = false;
  let pending = null; // { samples: Float32Array, rate: number }
  let status = { has_all: false, keys: [] };
  let ctx = null;
  let recorder = null;
  let soundWasOn = false;

  const audioCtx = () => ctx || (ctx = new (window.AudioContext || window.webkitAudioContext)());
  const keyLabel = (code) => code.replace(/^Key|^Digit/, "").replace(/^Numpad/, "Num ");

  /* ---------- screen open / close ---------- */
  async function open() {
    ed.hidden = false;
    await invoke("set_pinned", { pinned: true }); // file dialogs must not close the window
    await loadStatus();
    update();
  }

  async function close() {
    stopCapture();
    if (recorder) recorder.stop();
    ed.hidden = true;
    pending = null;
    drawWave();
    await invoke("set_pinned", { pinned: false });
  }

  function reset() {
    if (ed.hidden) return;
    ed.hidden = true;
    pending = null;
    invoke("set_pinned", { pinned: false });
  }
  window.thockEditor = { reset };

  async function loadStatus() {
    try { status = await invoke("custom_status"); } catch (e) { toast(String(e)); }
    renderList();
  }

  /* ---------- target: one key or all keys ---------- */
  function setMode(next) {
    mode = next;
    $("m-key").setAttribute("aria-checked", String(next === "key"));
    $("m-all").setAttribute("aria-checked", String(next === "all"));
    $("pick-key").hidden = next !== "key";
    $("all-note").hidden = next !== "all";
    stopCapture();
    update();
  }

  function startCapture() {
    capturing = true;
    const b = $("pick-key");
    b.classList.add("waiting");
    b.classList.remove("set");
    b.textContent = "Press a key…";
  }

  function stopCapture() {
    capturing = false;
    const b = $("pick-key");
    b.classList.remove("waiting");
    if (keyCode) {
      b.classList.add("set");
      b.textContent = keyLabel(keyCode);
    } else {
      b.classList.remove("set");
      b.textContent = "Click here, then press a key";
    }
  }

  // runs before app.js sees the key, so Escape and the chosen key do what the editor needs
  window.addEventListener("keydown", (e) => {
    if (ed.hidden) return;
    if (e.key === "Escape") {
      e.stopImmediatePropagation();
      if (capturing) stopCapture(); else close();
      return;
    }
    if (capturing) {
      e.preventDefault();
      e.stopImmediatePropagation();
      keyCode = e.code;
      stopCapture();
      update();
    }
  }, true);

  /* ---------- turning audio into a clean key sound ---------- */
  function clean(buf) {
    const rate = buf.sampleRate;
    const n = buf.length;
    const mono = new Float32Array(n);
    for (let c = 0; c < buf.numberOfChannels; c++) {
      const d = buf.getChannelData(c);
      for (let i = 0; i < n; i++) mono[i] += d[i] / buf.numberOfChannels;
    }
    let peak = 0;
    for (let i = 0; i < n; i++) peak = Math.max(peak, Math.abs(mono[i]));
    if (peak < 0.003) throw new Error("That audio is silent.");

    // start at the first loud moment, stop at the end of the click (or after MAX_SECONDS)
    let start = 0;
    while (start < n && Math.abs(mono[start]) < peak * 0.08) start++;
    start = Math.max(0, start - Math.round(rate * 0.003));
    let end = Math.min(n, start + Math.round(rate * MAX_SECONDS));
    let last = end - 1;
    while (last > start && Math.abs(mono[last]) < peak * 0.03) last--;
    end = Math.min(n, Math.max(last + Math.round(rate * 0.025), start + Math.round(rate * 0.02)));

    const out = mono.slice(start, end);
    const gain = 0.9 / peak;
    const fin = Math.min(out.length >> 1, Math.round(rate * 0.001));
    const fout = Math.min(out.length >> 1, Math.round(rate * 0.008));
    for (let i = 0; i < out.length; i++) {
      let g = gain;
      if (i < fin) g *= i / fin;
      if (i >= out.length - fout) g *= (out.length - 1 - i) / fout;
      out[i] *= g;
    }
    return { samples: out, rate };
  }

  function toWav(samples, rate) {
    const buf = new ArrayBuffer(44 + samples.length * 2);
    const v = new DataView(buf);
    const text = (o, s) => { for (let i = 0; i < s.length; i++) v.setUint8(o + i, s.charCodeAt(i)); };
    text(0, "RIFF"); v.setUint32(4, 36 + samples.length * 2, true); text(8, "WAVE");
    text(12, "fmt "); v.setUint32(16, 16, true); v.setUint16(20, 1, true); v.setUint16(22, 1, true);
    v.setUint32(24, rate, true); v.setUint32(28, rate * 2, true); v.setUint16(32, 2, true); v.setUint16(34, 16, true);
    text(36, "data"); v.setUint32(40, samples.length * 2, true);
    for (let i = 0; i < samples.length; i++) {
      v.setInt16(44 + i * 2, Math.round(Math.max(-1, Math.min(1, samples[i])) * 32767), true);
    }
    return new Uint8Array(buf);
  }

  function drawWave() {
    const c = $("wave");
    const g = c.getContext("2d");
    g.clearRect(0, 0, c.width, c.height);
    if (!pending) return;
    const { samples } = pending;
    const bars = 96;
    const step = Math.max(1, Math.floor(samples.length / bars));
    g.fillStyle = "#f2f2f2";
    for (let b = 0; b < bars; b++) {
      let m = 0;
      for (let i = b * step; i < Math.min(samples.length, (b + 1) * step); i++) m = Math.max(m, Math.abs(samples[i]));
      const h = Math.max(3, m * (c.height - 12));
      const x = (b + 0.5) * (c.width / bars);
      g.fillRect(x - 2, (c.height - h) / 2, 4, h);
    }
  }

  function usePcm(result) {
    pending = result;
    drawWave();
    const ms = Math.round((result.samples.length / result.rate) * 1000);
    $("ed-msg").textContent = `Ready: ${ms} ms. Listen to it, then save.`;
    update();
    play();
  }

  async function useBuffer(arrayBuffer) {
    try {
      const decoded = await audioCtx().decodeAudioData(arrayBuffer);
      usePcm(clean(decoded));
    } catch (e) {
      toast(e && e.message && e.message.startsWith("That") ? e.message : "Could not read that audio.");
    }
  }

  function play() {
    if (!pending) return;
    const c = audioCtx();
    if (c.state === "suspended") c.resume();
    const b = c.createBuffer(1, pending.samples.length, pending.rate);
    b.copyToChannel(pending.samples, 0);
    const src = c.createBufferSource();
    src.buffer = b;
    src.connect(c.destination);
    src.start();
  }

  /* ---------- recording ---------- */
  function setRecordingUi(on) {
    $("rec").classList.toggle("recording", on);
    $("rec-label").textContent = on ? "Stop" : "Record";
  }

  async function toggleRecord() {
    if (recorder) { recorder.stop(); return; }
    let stream;
    try {
      stream = await navigator.mediaDevices.getUserMedia({
        audio: { echoCancellation: false, noiseSuppression: false, autoGainControl: false },
      });
    } catch (e) {
      toast("No microphone access. Allow it, or upload a file instead.");
      return;
    }
    // Thock's own click sounds would be picked up by the microphone: pause them while recording
    soundWasOn = state.settings.enabled;
    if (soundWasOn) await invoke("set_enabled", { enabled: false });

    const chunks = [];
    const rec = new MediaRecorder(stream);
    recorder = rec;
    rec.ondataavailable = (e) => chunks.push(e.data);
    rec.onstop = async () => {
      stream.getTracks().forEach((t) => t.stop());
      recorder = null;
      setRecordingUi(false);
      if (soundWasOn) await invoke("set_enabled", { enabled: true });
      soundWasOn = false;
      if (chunks.length) await useBuffer(await new Blob(chunks).arrayBuffer());
    };
    rec.start();
    setRecordingUi(true);
    $("ed-msg").textContent = "Recording… press the key on your keyboard, then tap Stop.";
    setTimeout(() => { if (recorder === rec && rec.state === "recording") rec.stop(); }, MIC_LIMIT_MS);
  }

  /* ---------- saving ---------- */
  function canSave() {
    return !!pending && (mode === "all" || !!keyCode);
  }

  function update() {
    $("ed-play").disabled = !pending;
    $("ed-save").disabled = !canSave();
    $("ed-save").textContent = mode === "all" ? "Save for all keys" : keyCode ? `Save for ${keyLabel(keyCode)}` : "Save";
  }

  async function save() {
    if (!canSave()) return;
    const target = mode === "all" ? "all" : keyCode;
    try {
      status = await invoke("save_custom_sound", { target, wav: Array.from(toWav(pending.samples, pending.rate)) });
      renderList();
      await refresh();
      toast(mode === "all" ? "Saved for all keys." : `Saved for ${keyLabel(keyCode)}.`);
    } catch (e) {
      toast(String(e));
    }
  }

  function chip(label, target) {
    const el = document.createElement("span");
    el.className = "chip-s";
    el.append(label);
    const x = document.createElement("button");
    x.textContent = "×";
    x.title = "Remove";
    x.setAttribute("aria-label", `Remove ${label}`);
    x.addEventListener("click", async () => {
      try {
        status = await invoke("remove_custom_sound", { target });
        renderList();
        await refresh();
      } catch (e) { toast(String(e)); }
    });
    el.appendChild(x);
    return el;
  }

  function renderList() {
    const box = $("mine-list");
    box.textContent = "";
    if (status.has_all) box.appendChild(chip("All keys", "all"));
    for (const k of status.keys) box.appendChild(chip(keyLabel(k), k));
    if (!status.has_all && !status.keys.length) {
      const p = document.createElement("span");
      p.className = "muted";
      p.textContent = "Nothing yet. Tip: set “All keys” first, then give single keys their own sound.";
      box.appendChild(p);
    }
    $("ed-reset").hidden = !status.has_all && !status.keys.length;
  }

  /* ---------- wiring ---------- */
  $("mine").addEventListener("click", open);
  $("ed-back").addEventListener("click", close);
  $("m-key").addEventListener("click", () => setMode("key"));
  $("m-all").addEventListener("click", () => setMode("all"));
  $("pick-key").addEventListener("click", startCapture);
  $("rec").addEventListener("click", toggleRecord);
  $("upload").addEventListener("click", () => $("file").click());
  $("file").addEventListener("change", async (e) => {
    const f = e.target.files && e.target.files[0];
    e.target.value = "";
    if (f) await useBuffer(await f.arrayBuffer());
  });
  $("ed-play").addEventListener("click", play);
  $("ed-save").addEventListener("click", save);
  $("ed-reset").addEventListener("click", async () => {
    try {
      status = await invoke("reset_custom_sounds");
      renderList();
      await refresh();
      toast("All your sounds were removed.");
    } catch (e) { toast(String(e)); }
  });
})();
