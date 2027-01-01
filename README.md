# Alaat

A lightweight, Desktop widget app for Windows built with Rust and [GPUI](https://gpui.rs).

![Widget Pack Minima](assets/screenshot.png)

Instead of spawning a separate OS window per widget, Alaat renders every active widget on a **single transparent desktop canvas** with dynamic click-through so empty desktop areas pass clicks straight through to icons and wallpaper.

## Features

- **Single Desktop Canvas** — One frameless, DPI-aware transparent layer sized to your monitor's work area (respecting the taskbar with a `20px` safe-area margin).
- **Dynamic Click-Through** — Clicking empty space between widgets passes through to the desktop; clicking a widget reveals its corner controls.
- **Smooth Animations** — 60fps ease-out animations for launch fade-in, removal fade-out, and grid repositioning, dropping to low-overhead idle polling.
- **Grid Positioning Mode** — Click a widget's top-left **Position** icon to enter edit mode with full-screen grid dots, Android-style `20px` grid snapping, dragging across all widgets at once, per-widget **Close** buttons, and a bottom-center **Save / Discard** bar.
- **System Tray** — Closing the manager window hides it to the Windows system tray while desktop widgets stay active (left-click to reopen, right-click to toggle visibility or quit).
- **Win + D Safe** — Automatically restores the desktop canvas if Windows minimizes it during Show Desktop, without interfering with restoring other apps.
- **Manager UI** — Responsive neutral UI (HeroUI-inspired tokens) with icon-only sidebar (`Store`, `Owned`, `Settings`) and **System / Light / Dark** theme mode (manager-only).
- **Geist Font Default** — Uses `Geist` automatically when installed on your system, falling back cleanly to the default system font.
- **Ultra-Lightweight Release Build** — Adaptive timers, cached DirectWrite font checks, cursor-delta hit-testing, and thin-LTO release profile.

## Widget Packs

Both **Minima Pack** (`WidgetTheme::Light`) and **Minima Dark** (`WidgetTheme::Dark`) include:

| Widget | Size | Description |
| --- | --- | --- |
| **Digital Clock** | `460 × 190` | Clean `128px` digital clock with optional `24h`, seconds, and date |
| **Analog Watch** | `160 × 160` | Minimal 3-hand watch face with live second hand |
| **Date** | `160 × 160` | Weekday, month, and zero-padded 2-digit day (`01`–`31`) |
| **Day Progress** | `160 × 160` | `6 × 4` dot matrix showing elapsed percentage of today |
| **Year Progress** | `340 × 340` | `14 × 10` dot matrix showing elapsed percentage of the year |
| **Month Calendar** | `160 × 160` | Compact monthly grid with today highlighted |
| **Week Calendar** | `340 × 160` | Current week strip (`Mo–Su`) with today highlighted |
| **Calendar Split** | `340 × 160` | Split view with month/weekday/day and mini month calendar |

## Requirements

- Windows 10/11
- Rust toolchain (`stable-x86_64-pc-windows-msvc`)
- Visual Studio Build Tools with **Desktop development with C++** (`link.exe`)

## Build & Run

```powershell
# Development
cargo run

# Optimized release build
cargo build --release
```

Configuration is saved automatically to `%APPDATA%\alaat\state.json`.

## Project Structure

```text
src/
├── main.rs            # App entry point, 2-window setup, tray & click-through loop
├── desktop_canvas.rs  # Single Rainmeter-style desktop layer, widgets, grid & animations
├── manager.rs         # Responsive Store / Owned / Settings window
├── state.rs           # WidgetTheme enum, WidgetConfig, persistence & grid math
├── tray.rs            # Native Win32 system tray icon & menu
└── win32.rs           # Work area, click-through, Z-order & Win+D recovery helpers
```
