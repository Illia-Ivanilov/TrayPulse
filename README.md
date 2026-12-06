<img src="assets/brand/logo-256.png" alt="TrayPulse logo" width="128">

# TrayPulse

A lightweight Windows tray monitor written in Rust. It shows CPU load, RAM usage, GPU temperature, mouse battery and a timer as separate tray icons. By default each icon is a silhouette (CPU, RAM, thermometer, mouse, timer ring) that fills by level and changes colour by status (green, yellow, red), drawn from pixel grids at 16, 20, 24 and 32 px. Digits mode is the fallback, with the same yellow/red status colours: choose «Фигуры» or «Цифры» in the «Вид» submenu of the tray menu to switch. No administrator rights, no drivers, no network access.

![TrayPulse tray icons](docs/banner.jpg)

## Install

1. Download `traypulse.exe` from the GitHub Releases page.
2. Put it in any folder, for example `%LOCALAPPDATA%\Programs\TrayPulse`, and run it.
3. Optional autostart: tick «Автозапуск» in the tray menu. It stores the current exe path, so move the exe to its final place first.

Uninstall: untick «Автозапуск», choose «Выход», then delete the exe, `%APPDATA%\traypulse` and `%LOCALAPPDATA%\traypulse`.

## Limits of 0.1

- Mouse battery: only the Hellyberry HM47 Pro through its 2.4 GHz dongle (accuracy about ±10 %, the protocol is undocumented).
- GPU temperature comes from D3DKMT and is verified on NVIDIA only. The icon is hidden if no adapter reports a temperature.
- No CPU temperature.
- Russian UI only.
- Windows 11, x64 (verified). Windows 10 is not verified.

## SmartScreen

The exe is not signed, so Windows may show "Windows protected your PC". Click «Подробнее» ("More info"), then "Run anyway". Some antivirus tools may also warn about programs that write to the `Run` registry key (the autostart feature).

## Pinning tray icons

Windows hides new tray icons in the overflow flyout by default.

- Windows 11: Settings › Personalization › Taskbar › Other system tray icons › turn on `TrayPulse` (each icon is listed separately).
- Windows 10: Settings › Personalization › Taskbar › "Select which icons appear on the taskbar".
- Either version: drag the icons from the overflow flyout onto the taskbar.

## Files

- Config: `%APPDATA%\traypulse\config.toml`, created the first time you change anything in the menu (show or hide an icon, switch «Вид») (or create it by hand). Keys: `icon_style` (`shapes` or `digits`), `poll_interval_ms`, `gpu_interval_s`, `mouse_interval_s`, `timer_minutes`, the warning and critical thresholds (`cpu_warn`, `ram_crit`, `mouse_low` and similar), the `[icons]` table with `cpu`, `ram`, `gpu`, `mouse` and `timer`, and optional `[colors.dark]` / `[colors.light]` tables. Out-of-range values are clamped; a corrupt file is renamed to `config.toml.bad` and defaults are used.
- Log: `%LOCALAPPDATA%\traypulse\traypulse.log`.

Nothing leaves the machine.

## Build from source

```
cargo build --release
```

Needs the MSVC toolchain and the Windows SDK. The result is `target/release/traypulse.exe`.
