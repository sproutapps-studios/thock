<p align="center"><img src="docs/logo.svg" width="96" alt="Thock logo"></p>

# Thock

Free, open-source mechanical keyboard sounds that live in your tray. Pick a sound, type anywhere, enjoy.

- **Six sound packs included**: Cherry MX Blue / Brown / Red, Thocky Deep, Topre / Soft, Typewriter (all CC0, see [`sound-packs/CREDITS.md`](sound-packs/CREDITS.md))
- **Tray app**: click the icon for a small glass-style window with the sound list, volume and pitch variation
- **Natural sound**: every key press gets a slightly different pitch
- **Your own sounds**: drop a Mechvibes-style pack into the packs folder
- **Private**: reads which keys are down to play a sound, never records or sends what you type, uses no network
- `Ctrl + Alt + Shift + T` turns the sound on and off

> **Status:** early version. Windows is the main target. The code is written for macOS too, but that has not been built or tested yet.

## Install (Windows)

1. Download the installer from the [latest release](../../releases/latest) and run it.
2. Windows may show a SmartScreen warning because the app is not code-signed. Click **More info**, then **Run anyway**.
3. Click the arrow in the taskbar tray area and drag the Thock icon out to keep it visible.

## Add your own sounds

Click the folder button in Thock to open the packs folder, then put a pack folder inside it and reopen the window.
A pack is a folder with a `config.json` and its audio files, in the [Mechvibes](https://mechvibes.com) **config version 2, `"definition_method": "multi"`** format: one entry per key (`"KeyA"`, `"Space"`, `"Enter"`, ...) with an `audio_file` and `timing` `[[start_ms, duration_ms]]`. `.wav` files (8 to 32 bit, any sample rate) are supported. Single-file packs (`"definition_method": "single"`) are not supported yet and are reported as unsupported.

A pack with the same `id` as a bundled one replaces it.

## Build from source

You need [Rust](https://rustup.rs) and Node.js. On Windows also the "Desktop development with C++" build tools and WebView2 (already part of Windows 11).

```bash
npm install
npm run dev        # run the app
npm run build      # create the installer in target/release/bundle
cargo test -p thock-core   # unit tests for sound packs, key mapping and settings
```

## How it works

| Part | What it does |
| --- | --- |
| `crates/thock-core` | Platform-independent logic with unit tests: sound pack loading (WAV decoding, slicing, fades), key name mapping, settings |
| `src-tauri` | The app: key listener, audio thread (rodio), tray icon, settings window |
| `ui` | The settings window (plain HTML, CSS and JavaScript, no build step) |
| `docs` | The project website, published with GitHub Pages |

On Windows the key listener reads the keyboard state a few times per millisecond instead of installing a keyboard hook, so it cannot slow down or interfere with your typing (dead keys such as `^` and `´` keep working).

## Website

The `docs/` folder is the project website. In the repository settings, set **Pages > Source** to **GitHub Actions**. Before publishing, set `REPO` at the bottom of `docs/index.html` to `your-github-name/thock`.

## Logo

Logo drafts are in `branding/`. To switch the app icon, tray icon and website logo: `scripts/use-logo.sh branding/<logo>.svg`.

## Roadmap

- macOS build and test (needs Input Monitoring permission)
- Key-release sounds
- Single-file Mechvibes packs
- Code signing

## License

MIT, see [`LICENSE`](LICENSE). Sound packs are CC0, credits in [`sound-packs/CREDITS.md`](sound-packs/CREDITS.md). "Cherry MX", "Topre" and similar names are trademarks of their owners and are used only to describe the recorded keyboards.
