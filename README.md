# MSI Stealth RGB Tool

A small Windows tool, written in Rust, that controls the lights of the MSI Stealth 18 AI Studio without SteelSeries GG.

## Features

- **Per-key colors:** paint single keys, use 1 to 6 colors with a blend from hard to smooth, offset, scale, 8 directions, a x99 scale for a scattered look, desaturation and an animated wave, and give the numpad its own color.
- **Looks:** Rainbow (default), a breathing toggle, Droplets, Aurora, Fire, Matrix rain, Twinkle, Scanner, Thunder (adjustable lightning), Solar system, Solar flare, Ether, League of Legends and CS2 (editable key colors, with breathing per color or for all keys).
- **Typing effects:** pressed keys only, key glow, ripple and crosshair. The keyboard can also stay dark until you type.
- **Pads and logo:** the three bottom pads and the lid logo can follow the keyboard or use their own settings.
- **Layouts:** German (QWERTZ) and US presets, installed Windows key legends and a layout editor.
- **Background mode:** the lights keep running after you close the window, with an optional "Start with Windows".

Key presses are used only for the lighting effects and are never stored.

## Build

1. Download the repository (**Code > Download ZIP**) and unpack it.
2. Optional: put an `.ico` next to `build.bat` to use it as the icon of the exe, window and tray.
3. Double-click `build.bat`. It installs what is missing (Microsoft C++ Build Tools, and Rust into `.\rust`), closes running copies and builds.
4. `MSI Stealth RGB Tool.exe` appears next to `build.bat`. At the end you can let the script delete the `rust` and `target` folders.

## Use

1. Start `MSI Stealth RGB Tool.exe` and set **Laptop lights** to **On**. SteelSeries GG is not needed and can be uninstalled.
2. The tray icon is there whenever the tool runs. **Minimize** leaves only the icon, and closing the window does the same while the lights are on. **Start minimized** opens the tool in the tray.
3. Right-click the tray icon for **Open**, **Sound** (on or off), **Start with Windows** and **Close**.
4. **Off** keeps the keys black, the logo red and the pads blue (colors under **Pads & logo**). The tool stays in the tray to hold them.
5. **Sound** adds optional, synthesized key and look sounds. They fade in over 3 seconds when switched on.

Starting the exe closes older copies, so only one drives the lights. Settings are stored in `%APPDATA%\msi_rgb_tool.json`.

## Hardware

| Light | USB ID |
|---|---|
| Keyboard | `1038:1122` |
| Light bar (possibly also the logo) | `1038:115F` |

## Warning

Use at your own risk. This is an unofficial tool, not made or supported by MSI or SteelSeries. A malformed command can permanently disable the backlight on some SteelSeries controllers. The tool was made for one laptop, and not every light zone has been confirmed. Do not use it on other models without checking the protocol first.

See `handoff.md` for development notes.
