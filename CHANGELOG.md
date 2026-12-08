# Changelog

## [0.2.0] – 2026-12-08

### Added
- Shape icons drawn from pixel grids: silhouettes that fill by level (CPU, RAM, GPU, mouse battery, timer ring); `icon_style = "shapes"` is the default, «Цифры» stays available.
- Status colours by configurable thresholds: green, yellow, red for shapes; yellow and red for digits; a charging mouse is green. Overrides in `[colors.dark]` / `[colors.light]`.
- New logo: application icon, README logo and banner.
- Context menu: «Значки» (show or hide GPU, mouse and timer icons, keys in `[icons]`), «Вид» (radio items «Фигуры» / «Цифры»), «Таймер» submenu, «О программе» with the version, menu icons.
- Per-user installer `TrayPulse-Setup-<version>.exe` (no administrator rights): folder page on the first install, Russian, English and Ukrainian wizard, autostart task, upgrade keeps settings, uninstall asks about settings. Released next to the portable `traypulse.exe`.

### Changed
- Tray digits are drawn with a built-in pixel font instead of a GDI font.
- Placeholder «TP» icon removed.

## [0.1.0] – 2026-12-03

- First release: CPU, RAM, GPU temperature, mouse battery and timer as tray icons with drawn digits.
