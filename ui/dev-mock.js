/* Development helper: lets ui/index.html run in a normal browser (without Tauri) for design work.
   It does nothing inside the real app, where window.__TAURI__ already exists. */
(function () {
  if (window.__TAURI__) return;
  const state = {
    settings: { enabled: true, volume: 0.7, pitch_variation: 0.35, pack_id: "thocky-deep", launch_at_login: false, key_pitch: {}, key_sound: {} },
    current_pack_id: "thocky-deep",
    packs: [
      { id: "cherry-mx-blue-clicky", name: "Cherry MX Blue (Clicky)", tags: ["Cherry MX", "Blue", "Clicky"], builtin: true },
      { id: "cherry-mx-brown-tactile", name: "Cherry MX Brown (Tactile)", tags: ["Cherry MX", "Brown"], builtin: true },
      { id: "cherry-mx-red-linear", name: "Cherry MX Red (Linear)", tags: ["Cherry MX", "Red"], builtin: true },
      { id: "thocky-deep", name: "Thocky Deep", tags: ["Thocky", "Deep", "Muffled"], builtin: true },
      { id: "topre-soft-marbly", name: "Topre / Soft (Rainy 75)", tags: ["Topre", "Soft"], builtin: true },
      { id: "typewriter-hermes", name: "Typewriter (Hermes Precisa 305)", tags: ["Typewriter"], builtin: true },
      { id: "my-pack", name: "My Custom Pack", tags: ["Custom", "Linear"], builtin: false },
    ],
    warnings: [],
    version: "0.1.0",
    vibrancy: new URLSearchParams(location.search).get("solid") === null,
    hotkey: "Ctrl + Alt + Shift + T",
    user_packs_dir: "C:\\Users\\you\\AppData\\Roaming\\app.thock.desktop\\packs",
  };
  if (new URLSearchParams(location.search).has("six")) state.packs.pop();
  const custom = new URLSearchParams(location.search).has('demo') ? { has_all: true, keys: ['KeyA', 'Space', 'Enter'] } : { has_all: false, keys: [] };
  if (new URLSearchParams(location.search).has('editor')) window.addEventListener('load', () => setTimeout(() => document.getElementById('mine').click(), 50));
  const listeners = {};
  window.__TAURI__ = {
    core: {
      invoke: async (cmd, args) => {
        if (cmd === "get_state") return JSON.parse(JSON.stringify(state));
        if (cmd === "set_enabled") state.settings.enabled = args.enabled;
        if (cmd === "set_volume") state.settings.volume = args.volume;
        if (cmd === "set_pitch") state.settings.pitch_variation = args.pitch;
        if (cmd === "set_key_pitch") { (window.__calls = window.__calls || []).push([cmd, args]); if (args.semitones) state.settings.key_pitch[args.code] = args.semitones; else delete state.settings.key_pitch[args.code]; }
        if (cmd === "set_key_sounds") { (window.__calls = window.__calls || []).push([cmd, args]); state.settings.key_sound[state.settings.pack_id] = args.sounds; }
        if (cmd === "set_key_pitches") { (window.__calls = window.__calls || []).push([cmd, args]); state.settings.key_pitch = args.pitches; }
        if (cmd === "preview_key") (window.__calls = window.__calls || []).push([cmd, args]);
        if (cmd === "open_pitch_window") { (window.__calls = window.__calls || []).push([cmd, args]); }
        if (cmd === "set_pack") state.settings.pack_id = args.id;
        if (cmd === "set_launch_at_login") state.settings.launch_at_login = args.enabled;
        if (cmd === "custom_status") return JSON.parse(JSON.stringify(custom));
        if (cmd === "save_custom_sound") {
          if (args.target === "all") { custom.keys = []; custom.has_all = true; }
          else if (!custom.keys.includes(args.target)) custom.keys.push(args.target);
          return JSON.parse(JSON.stringify(custom));
        }
        if (cmd === "remove_custom_sound") {
          if (args.target === "all") custom.has_all = false; else custom.keys = custom.keys.filter((k) => k !== args.target);
          return JSON.parse(JSON.stringify(custom));
        }
        if (cmd === "reset_custom_sounds") { custom.has_all = false; custom.keys = []; return JSON.parse(JSON.stringify(custom)); }
        return null;
      },
    },
    event: {
      listen: async (name, fn) => {
        (listeners[name] = listeners[name] || []).push(fn);
      },
    },
  };
  window.__mockEmit = (name, payload) => (listeners[name] || []).forEach((f) => f({ payload }));
})();
