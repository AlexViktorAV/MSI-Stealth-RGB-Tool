# Handoff: custom RGB tool for MSI Stealth 18 AI Studio

## Goal
Replace SteelSeries GG with a small, modern tool that controls every light on the notebook independently.

## Hardware
| Light | What is known | What is unknown |
|---|---|---|
| Keyboard, per-key RGB, 6 rows + numpad | SteelSeries controller | USB ID (candidates 1038:113A, 1038:1122) |
| Bottom strip, 3 independent pads | One horizontal line | Controller (candidates 1038:114B, 1038:1161) |
| Lid logo | Lights up at power-on | Whether software can control it |

## Research (2026-12-25, nothing confirmed for this exact model)
- Keyboard: 1038:1122 or 113A. A Stealth 16 (same generation) uses 1122.
- Light bar: 1038:1161 (4 zones; on a Raider A18 it covers light bar/logo) or 114B (53-LED matrix bar). 1161 seems likelier for 3 pads.
- 1038:205x / 204E can be SteelSeries GG virtual keyboards, not the RGB controller.

## Requirements
- Own color for any single key.
- Hue gradient across the keyboard, horizontal or vertical, with masking of specific colors.
- One color per row.
- On keypress: keyboard lights for about 5 s, then fades off slowly.
- On keystroke: ripple moving to adjacent keys.

## Decisions (proposed by Claude)
- Rust, `eframe`/`egui` for the GUI, `hidapi` for hardware.
- Layers, bottom to top: base (rows or gradient), painted keys, keypress effect.
- Effects are computed from physical key positions.
- Keypresses are used for lighting only and never stored.

## Status
- `msi_rgb_probe.bat` delivered earlier, not in this zip, output not yet received. Same job, read-only, in PowerShell:
  `Get-PnpDevice -PresentOnly | ? InstanceId -match 'VID_1038' | fl Class,FriendlyName,InstanceId | Out-File msi_rgb_probe.txt`
- Tool code: GUI and effects preview written, not compiled or tested. No hardware writes. Keys are read only while the window is focused.
- Added in code: "Wake all" (whole keyboard) and "Key glow" (pressed key only) modes.
- 2026-12-25: `cargo check` for Windows (GNU target, Rust 1.100.1) passes. Not run, no MSVC build. Fixed logo clipping, numpad +, one compiler warning.
- Preview limits: Shift, Ctrl, Alt, Win, Fn, Caps do not trigger effects (needs Raw Input). Layout is US, 100 keys; MSI lists 99 for the US A1VHG.

- `run.bat`: installs C++ Build Tools if missing, puts Rust in `.\rust`, builds and starts. Not tested.

- Added: installed Windows layouts + QWERTY/QWERTZ legends, ANSI/ISO presets, layout editor, stacked effects, global key watcher (`src/win.rs`, low-level hook), save to `%APPDATA%\msi_rgb_tool.json`. Compile-checked only. This replaces "keys are read only while focused".

- Added: wave direction arrows with adjustable split; `msi_rgb_probe.bat` is back in the zip (not run on Windows).

- Added: undo/redo, layout revert and export (`layout_changes.txt` next to the exe). DE preset follows the user's description (half-height top row, thin ^ key, AltGr < Copilot Fn). Sizes are estimates.

- Added: edge resize in Edit layout, snapping to 1/2, 4/5 (width), 1, or larger sizes already in the layout. Not tried by hand.

## Next steps
1. GUI and effects engine with on-screen preview only. No hardware writes.
2. Run the probe and send `msi_rgb_probe.txt`.
3. Hardware backend for the confirmed controllers. Test one steady color first, then measure frame rate.
4. Background key detection (Raw Input), tray icon, saved profiles.

## Cautions
- A malformed command can brick the RGB on some of these controllers. Send nothing until the ID and protocol are confirmed.
- Close GG while this tool runs.

## References
- https://github.com/Askannz/msi-perkeyrgb (protocol for 1038:1122)
- https://github.com/swald54000/klc-light (1038:113A)
- https://github.com/Shadowjump/M-Helper/pull/11 (Windows, keyboard)
- https://github.com/Shadowjump/M-Helper/pull/12 (Windows, light bar 114B and 1161)
- https://www.spinics.net/lists/kernel/msg6242382.html (Linux patch, 1122 and 1161)

Check each project's license before reusing code.

- 2026-12-25: DE layout corrected from the user's description and made the default (Stealth 18 DE, QWERTZ): top row left of the numpad 6/7 wide, numpad + and Enter two rows tall, numpad 0 one key wide under 2, arrows one key to the right, Strg double width, "<>|" legend, "^°" legend. Pads half height.
- Logo: drop an SVG onto the window. It is tinted with the logo light color and kept in `%APPDATA%\msi_rgb_tool_logo.svg`. No logo artwork ships with the tool. Uses `resvg`.
- `cargo check` (Windows GNU target) passes. Not run on Windows.
- The layout, pad and logo box changes apply to Stealth 18 DE only; the US preset is as before. Settings saved by an earlier build are switched to Stealth 18 DE + QWERTZ once on load (colors kept, old file copied to `msi_rgb_tool.json.bak`).
- Later the same day (DE only, replaces the 6/7 rule and the tall main Enter): Esc to Entf contiguous; main block 14.5 units; "#" right of "+" (1.25); Enter 2 x 1; Backspace about 1.55; Tab 1.25, Caps 1.5, Shift 2; labels "^" and "<". Right Shift 1.5, Space 5.3 and the slightly wider number row are chosen to keep the edge flush. Backup name is now `msi_rgb_tool.v<N>.json.bak`.
- Added: multi-select in Edit layout (Ctrl/Shift+click, or drag a box). Groups only move, with the offset snapped to 0.25 key units. Compile-checked, mouse handling not tried by hand.
- Replaces "no artwork ships": `assets/msi_logo.svg` (traced from the user's picture; dragon plus a thinner shield border) is built in as the lid logo. Personal use, the tool will not be released. The DE logo box is now 2.5 x 3.

- 2026-12-26: hardware output added (`src/lights.rs`), off at every start. Type-checked for Windows (GNU target), packet contents checked against M-Helper's key list. Not run on Windows or on the laptop. Replaces "No hardware writes".
  - Writes only to 1038:1122/113A (keyboard), 1161 or 114B (light bar), interface MI_00, vendor usage page, 525-byte feature report. One colour report per controller; no effect or save commands. Effects are computed in the app, about 25 frames/s at most, resent every 2 s.
  - The window lists all SteelSeries interfaces found, so the probe is only needed if that list is empty.
  - Unconfirmed for this model: USB IDs; 1161 zones 0,1,2 = pads and 5 = logo (Stealth 18: guess); Copilot lit as id E4; (Pos1/Ende question closed, see below.)
  - Not handled: minimized window (animation probably freezes), tray icon.
- 2026-12-26, from the laptop: controllers are 1038:1122 (keyboard) and 1038:115F (ALC: light bar, maybe logo), both page FFC0, 525-byte feature report. SteelSeries GG is not installed. No light output reported yet.
  - 115F added with the 1161-style report (count 6, zones 0..5). Its zone numbers are unknown; "Find bar zone" lights one at a time. A controller that rejects a report is dropped, the others keep running.
- 2026-12-26: user reports light output works on the laptop; which lights and which bar zones not yet reported. Added: while a SteelSeries process runs, the window shows only a notice with a close button (not tried on Windows). Interfaces outside the vendor usage page are no longer listed.
- 2026-12-26, from the user: the two top row keys are Bild⬆ / Bild⬇ (Pos1 / Ende only with Fn; do not label them Pos1 / Ende). Codes changed to 149 / 151, lights 4B / 4E. Saved settings migrate (version 4, backup `msi_rgb_tool.v3.json.bak`).
- 2026-12-26: added "ripple falloff" slider (distance until a ripple has faded, 2 to 25 keys, default 15; also used by droplets).
- 2026-12-26: own settings per pad and logo (color, static/breathing/cycle, speed, reaction to any key, dark until typing). User reports that resizing freezes the window: not reproduced. Possible causes (unverified) addressed: logo SVG and label fonts re-rendered at every size, vsync. Minimum window size 900 x 500.
- 2026-12-26: right panel rebuilt as tabs (Look, Typing, Pads & logo, Setup) that hide settings without effect; quick looks; new animations Aurora, Fire, Matrix rain, Twinkle, Scanner; keypress effect Crosshair. Type-checked only, not run.
- 2026-12-26: quick looks and animation list merged into one "Look" list; added White (numpad optional), League of Legends and CS2 (only bound keys lit, editable by clicking; pads and logo dark unless they have own settings). Binds are from default layouts, check in game. Type-checked only.
- 2026-12-26: ripple/droplet fade is now cubic. Added "Clear painted keys" and "Reset all looks to default". User reported K always lit; probably painted (unconfirmed).
- 2026-12-26: closing the window with lights On saves and starts a windowless copy (`--background`) that keeps animating; opening the tool ends that copy and switches On. run.bat ends it before building. Type-checked only, not run; sleep/resume untested.
- 2026-12-26: fade is 1 - (distance / falloff)^3 as the user specified (replaces (1-x)^3).
- 2026-12-26: run.bat now starts the tool with `--on` if it had to end a running copy, so lights come back On after a rebuild. Not run.
- 2026-12-26: run.bat has a "Start with Windows" toggle (HKCU Run value MSI_RGB_Tool, starts `--background`). Not run.
- 2026-12-26: "Start with Windows" moved from run.bat into the GUI header (same HKCU Run value). Type-checked only, not run.
- 2026-12-26: added `build.bat`: builds, copies `msi_rgb_tool.exe` next to itself, does not start it, asks whether to delete `target` and `rust`. Replaces `run.bat`; `msi_rgb_probe.bat` is no longer needed. Not run on Windows.
- 2026-12-26: user saw colors flicker after a restart (two copies). New `src/tray.rs`: every start (also `--background`) closes older copies, found by hidden window class or exe name (renamed copies too). The background copy has a tray icon (Open, Start with Windows, Close). Minimize goes to tray. New `build.rs` builds in an `.ico` from the project folder. `run.bat`, `set_icon.bat`, `msi_rgb_probe.bat` are retired; user wants no `run.bat` again. Type-checked for Windows (GNU target) only, tray and MSVC build not run.
- 2026-12-26: user saw that after "Off" the keyboard's default rainbow returned after about a minute and pads/logo stayed frozen. Off now keeps sending: keys black, logo 255,0,0, pads 0,128,255 (editable); closing goes to the tray; tray Close sends that once. Last On/Off is kept in `msi_rgb_tool.state`. Added looks Thunder, Solar system, Solar flare, Ether (`src/looks.rs`), Sound tab with synthesized sounds (`src/sound.rs`, off by default), breathing toggle (replaces the "Breathing / wave" entry). Type-checked only; looks and sounds not seen or heard.
- 2026-12-26: user wants the exe named "MSI Stealth RGB Tool.exe"; `build.bat` now copies it under that name and deletes an old `msi_rgb_tool.exe` next to it.
- 2026-12-26: color controls replaced: 1 to 6 colors, smooth (forward around the color wheel) or hard, offset, scale 0.1 to 3, tilt, wave toggle, desaturate. "My colors", "White", row colors and "Use row color" removed; Rainbow is the default. Thunder has a lightning aggressiveness slider. Settings version 5 (backup `msi_rgb_tool.v4.json.bak`). Not compiled.
- 2026-12-26: Smooth/Hard is now a linear blend slider (0 to 1); tilt is now an 8-way direction control, the wave travels along the arrow. Settings version 6. Not compiled.
- 2026-12-26: color pickers and "Spread evenly" removed: the 1 to 6 colors are always evenly spaced hues, offset shifts them. Added a x99 scale toggle (deterministic, no random seed). Not compiled.
- 2026-12-26: League/CS2 panel: swatches of the used colors, black (off), add / change / remove a color, breathing per color or for all keys. Paint / Erase buttons replaced there. Not compiled.
- 2026-12-26: octagon replaced by a 0 to 7 direction slider for Rainbow, Droplets, Twinkle and Scanner. Droplets drift, stars travel and the scanner sweeps one way along it. Not compiled.
- 2026-12-26: tray icon whenever the tool runs (window too); "Start minimized" toggle (flag file `%APPDATA%\msi_rgb_tool.minimized`; tray Open passes `--show`); removed the "Minimize or close" line. Changes `main.rs`, `tray.rs`, `win.rs`. Not compiled.
- 2026-12-26: user likes the sounds. Added master plus keystroke / event / ambience volumes, thunder delay spread (0 to 8 s), and random close / far, short / long thunder. Changes `main.rs`, `sound.rs`. Not compiled, new thunder not heard.
- 2026-12-26: master volume is live (0 mutes, playing sounds keep running); "Sound on" off or lights Off drops everything at once. A new thunder strike fades out the previous one, so aggressiveness does not change loudness. Changes `main.rs`, `sound.rs`. Not compiled, not heard.
- 2026-12-26: typing effects Horizontal and Vertical added next to Crosshair; droplets stay round. Not compiled.
- 2026-12-26: master volume is squared (user found it too loud); sound sliders step by 0.1. Not compiled.
- 2026-12-26: user: sounds sometimes start late. Likely cause: the output was opened per sound and closed after 3 s. Now opened when sound is switched on and kept 60 s past the last sound (an open output may hold off Windows sleep for that time); reopened if a write fails. 3 s fade-in on every switch-on (also app start and tray handover). Tray menu has "Sound", saved at once. Changes `sound.rs`, `tray.rs`, `main.rs`. Not run or heard on Windows.
