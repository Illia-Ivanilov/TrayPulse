# Changelog

All notable changes to this project are documented in this file. The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [0.2.0] - 2026-12-08

### Added
- Shape icons drawn from pixel grids: silhouettes that fill by level (CPU, RAM, GPU, mouse battery, timer ring); `icon_style = "shapes"` is the default, «Цифры» stays available.
- Status colours by configurable thresholds: green, yellow, red for shapes; yellow and red for digits; a charging mouse is green. Overrides in `[colors.dark]` / `[colors.light]`.
- New logo replaces the placeholder «TP» icon: application icon, README logo and banner.
- Context menu: «Значки» (show or hide each icon: CPU, RAM, GPU, mouse, timer; the GPU, mouse and timer toggles are new, keys in `[icons]`), «Вид» (radio items «Фигуры» / «Цифры»), «Таймер» submenu, «О программе» with the version, menu icons.
- Per-user installer `TrayPulse-Setup-<version>.exe` (no administrator rights): folder page on the first install, Russian, English and Ukrainian wizard, autostart task, upgrade keeps settings, uninstall asks about settings. Released next to the portable `traypulse.exe`.

### Changed
- Tray digits are drawn with a built-in pixel font instead of a GDI font.
- The menu is restructured: the CPU and RAM toggles moved into «Значки»; the timer durations, «Секундомер» and «Сброс» moved into the «Таймер» submenu.
- The default view is now shapes: a 0.1 config without `icon_style` shows shapes. Set `icon_style = "digits"` to keep digits.

## [0.1.0] - 2026-12-03

- First release: CPU, RAM, GPU temperature, mouse battery and timer as tray icons with drawn digits.
