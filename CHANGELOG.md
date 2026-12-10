# Changelog

All notable changes to Thock are listed here.

## 0.2.0 - Key pitch

### Added
- Key pitch window: give every key its own pitch, from -12 to +12 semitones in half-step increments.
- Keyboard layouts: ANSI or ISO, in 60%, 75%, 80% and 100% sizes. Your choice is remembered.
- Drag and drop: drag one key onto another to copy its pitch.
- Multi-select: Ctrl/Cmd+click selects several keys. Dropping a pitch on one of them sets all of them.
- Per-key controls: pitch slider, Play, Reset key, "Set all keys to this" and Reset all.
- Pitch markers: raised keys are tinted green, lowered keys grey, each showing its value (+3, -2).
- Physical keys: pressing a key on your keyboard selects it in the window.
- Settings from older versions keep working; key pitches are saved with your other settings.

### Changed
- The "Pitch variation" slider in the popover is replaced by a Key pitch button.
- The random variation slider now lives in the Key pitch window as Random variation.

### Notes
- The Menu key cannot be detected by Thock, so it is greyed out in the layout.

## 0.1.0 - First release

- Mechanical keyboard sounds for every key press, system-wide.
- Sound packs: Cherry MX Blue, Brown and Red, Thocky Deep, Topre / Soft, Typewriter, plus your own packs.
- Volume control, test sound and launch at login.
- Ctrl + Alt + Shift + T turns the sound on or off.
- Lives in the tray with a small popover.
