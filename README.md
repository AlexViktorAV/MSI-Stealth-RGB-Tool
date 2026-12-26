# MSI Stealth RGB Tool

A small Windows tool, written in Rust, that controls the lights of the MSI Stealth 18 AI Studio without SteelSeries GG.

## Features

- **Per-key colors:** paint single keys, use a rainbow gradient or one color per row, and give the numpad its own color.
- **Looks:** Rainbow wave, White, Breathing / wave, Droplets, Aurora, Fire, Matrix rain, Twinkle, Scanner, League of Legends and CS2.
- **Typing effects:** pressed keys only, key glow, ripple and crosshair. The keyboard can also stay dark until you type.
- **Pads and logo:** the three bottom pads and the lid logo can follow the keyboard or use their own settings.
- **Layouts:** German (QWERTZ) and US presets, installed Windows key legends and a layout editor.
- **Background mode:** the lights keep running after you close the window, with an optional "Start with Windows".

Key presses are used only for the lighting effects and are never stored.

## Build

1. Download the repository (**Code > Download ZIP**) and unpack it.
2. Double-click `build.bat`. It installs the Microsoft C++ Build Tools if they are missing (several GB, asks for admin) and puts Rust into `.\rust`.
3. `msi_rgb_tool.exe` appears next to `build.bat`. At the end you can let the script delete the `rust` and `target` folders.

## Use

1. SteelSeries GG is not needed and can be uninstalled. If you keep it, close it, because it overrides the lights.
2. Start `msi_rgb_tool.exe` and set **Laptop lights** to **On**.
3. Click **Save** to keep your settings. They are stored in `%APPDATA%\msi_rgb_tool.json`.

## Hardware

| Light | USB ID |
|---|---|
| Keyboard | `1038:1122` |
| Light bar (possibly also the logo) | `1038:115F` |

## Warning

Use at your own risk. This is an unofficial tool, not made or supported by MSI or SteelSeries. A malformed command can permanently disable the backlight on some SteelSeries controllers. The tool was made for one laptop, and not every light zone has been confirmed. Do not use it on other models without checking the protocol first.

See `handoff.md` for development notes.
