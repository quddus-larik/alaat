# Alaat Widget Engine Specification (`alaat-engine`)

## Core Rules

1. **Grid-based root sizing (no raw pixels)**
   - Every widget's root container MUST declare its size in grid units:
     - `1 box`, `2 boxes`, `4 boxes`, etc. (1 box = `160px`, gap between boxes = `20px`)
     - Or explicit dots: `dots = 4x4`, `dots = 8x4`, etc. (1 dot step = `20px`)
   - Raw pixel sizes (`px`) on the root container are **rejected** by the validator.
2. **Direction for non-square widgets**
   - If width != height (rectangular widget), `direction` is **required**:
     - `row` — horizontal rectangle (wider than tall)
     - `column` — vertical rectangle (taller than wide)
   - Square widgets (`width == height`) do not require `direction`.
3. **No outer margin on root container**
   - `margin`, `margin-top`, `margin-right`, `margin-bottom`, `margin-left` are **forbidden** on the root container.
   - Outer spacing and grid alignment are strictly owned by `alaat`'s `DesktopCanvasView`.
4. **CSS-like styling**
   - Supports familiar CSS properties mapped 1:1 to GPUI:
     - Layout: `display` (`flex`), `flex-direction` (`row`/`column`), `justify-content`, `align-items`, `flex-grow`, `flex-shrink`, `gap`, `padding`, `padding-*`, `width`, `height`, `min-width`, `min-height`, `max-width`, `max-height`, `overflow`
     - Visual: `background` / `background-color`, `color`, `border`, `border-width`, `border-color`, `border-radius`, `opacity`
     - Typography: `font-family`, `font-size`, `font-weight`, `text-align`, `line-height`
     - Spacing: `margin` / `margin-*` allowed **only on inner elements** (never root).
5. **Always shipped as a theme folder**
   - Every widget lives inside a theme folder, even if the theme contains only one widget:
     ```text
     my-theme/
     ├── theme.ini
     └── <widget-id>/
         ├── config.ini
         ├── layout.kdl
         └── assets/        # optional
     ```
6. **Network `fetch` & Windows API support**
   - Declared in `config.ini` via `[fetch.<name>]` and `[winapi.<name>]` sections.
   - Theme declares permissions in `theme.ini` under `[permissions]`.
   - Fetch responses are cached with `interval` (seconds) to keep CPU usage minimal.
7. **Conditional UI support**
   - `if "<expr>" { ... } else { ... }` nodes inside `layout.kdl`.
   - Conditional styles via `when "<expr>" key=value ...` inside any node.
   - Template interpolation inside text strings: `"{battery.percent}%"`, `"{time.hour_24}:{time.minute}"`.
8. **100% GPUI support**
   - Engine resolves INI + KDL + data + conditions into a pure `RenderNode` tree.
   - `gpui_renderer` maps every `RenderNode` and `ResolvedStyle` directly to GPUI 0.3.0 primitives (`div()`, flex layout, `bg`, `border`, `rounded`, `text_size`, `font_weight`, `text_color`, `opacity`, `svg()`, `img()`).

## Grid Math (`alaat` compatible)

| Unit | Formula | Example |
| :--- | :--- | :--- |
| `dot` / step | `20px` | `dots = 8x8` -> `160px × 160px` |
| `box` | `8 dots` = `160px` | `1 box` -> `160px × 160px` |
| `2 boxes` (`row`) | `2 × 160 + 20` | `340px × 160px` |
| `2 boxes` (`column`) | `160 × (2 × 160 + 20)` | `160px × 340px` |
| `4 boxes` (2×2 square) | `340px × 340px` | Year progress widget |

## INI Schema

### `theme.ini`
```ini
[theme]
id = minima
name = Minima
author = Alaat
description = Clean minimal widgets
variant = light ; light | dark

[permissions]
fetch = api.open-meteo.com
winapi = time, battery, system

[vars]
accent = #0a0a0a
```

### `<widget>/config.ini`
```ini
[widget]
id = battery
name = Battery
size = 1 box          ; or: 2 boxes | 4 boxes | 8x8 dots
direction = row       ; required when non-square (row | column)
refresh = 30          ; seconds

[winapi.battery]
provider = battery

[fetch.weather]
url = https://api.open-meteo.com/v1/forecast?latitude=0&longitude=0&current=temperature_2m
interval = 600
```

## KDL Schema (`layout.kdl`)

```kdl
widget background="#ffffff" border-radius="8px" padding="16px" flex-direction="column" justify-content="space-between" {
    row align-items="center" justify-content="space-between" {
        text "Battery" font-size="14px" color="#666666"
        if "battery.charging == true" {
            text "Charging" font-size="12px" color="#16a34a"
        }
    }
    text "{battery.percent}%" font-size="40px" font-weight="700" color="#0a0a0a" {
        when "battery.percent <= 20" color="#dc2626"
    }
}
```
