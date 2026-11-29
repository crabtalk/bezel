---
title: Materials
description: Two backdrop surfaces — a frosted card that blurs what it covers, and liquid glass that refracts it at the rim.
prompt: Put the floating inspector on liquid glass with an accent tint, and keep its close button above the thumbnail.
---

```rust
use theme::{Glass, Material, SurfaceStyle, Theme};
use ui::surface;

surface::of("card", SurfaceStyle::Material(Material::Regular), |theme, _, _| {
    div()
        .rounded(px(Theme::surface_radius()))
        .text_color(theme.text)
        .child("Inspector")
})

surface::of("preview", SurfaceStyle::Glass(Glass::Clear), move |_, _, _| {
    div()
        .rounded(px(Theme::surface_radius()))
        .child(thumbnail)
        .child(surface::layered(close_button))
})
.tint(Theme::of(cx).accent.opacity(0.3))
```

- Give each surface an element id that is stable across frames and unique in the window. Two native materials with one id drop the whole frame, and the error reaches only the `log`. Build its content inside the callback, using the supplied theme for foreground colors.
- Open the window with `window_background: theme.window_background_appearance()` and `window_background_blur: theme.window_blur.into()`, and keep `theme::appearance::observe_window` on it: the background follows `Brand::vibrancy`, and is put back after every theme change.
- Round the styled content; the surface takes its corner radius and clears its background.
- macOS and iOS use Liquid Glass from version 26; before it, macOS uses its popover material and iOS the system blur. Each foreground lives in its material's content view. System appearance and accessibility settings control native effects.
- A window without native materials — other platforms, and a headless run on macOS — draws the renderer's glass and its shadow where `theme::LENSED` and `glass` are on, and an opaque fill otherwise. `Surface::optics` tunes the renderer's glass.
- `surface::group` groups related glass surfaces without merging their shapes. `surface::layered` gives a GPU overlay a separate draw order.
- On macOS the glass casts the platform's own shadow, which no setting turns off. A native surface is clipped to the content mask in force where it paints, so an ancestor that clips cuts its shadow at that edge.
- Menus, dialogs, sheets and tooltips use `theme.popover_surface`.
- `surface::Backdrop::painted(window)` lists every backdrop the last frame painted, cached views included: native or the renderer's, its element id, its box and the clip it painted under. `window.composition_error()` says why the platform refused the last frame, which it then did not present.

## Selection

```rust
use ui::surface::{self, Control};

Control::new(div(), selected)
    .id(SharedString::from(format!("row-{index}")))
    .material(selected && surface::native_selection_on_chrome(theme))
    .rounded(px(Theme::control_radius()))
    .when(selected, |row| row.bg(theme.card_selected_bg()))
    .child(label)
```

- A `Control` paints its selected background with regular glass when `material` is on and it has an id: the native material where the window has them, the renderer's glass where it does not. Otherwise it paints the background it was given. A control with no id never paints glass.
- `surface::native_selection_on_chrome(theme)` is `theme.glass` with `Brand::selection_material` at `SelectionMaterial::Glass`. `SelectionMaterial::Fill` keeps the flat fill.
- `tabs::tab`, `tabs::chip`, toggle-group segments and menu cells are `Control`s and select this way.
- `surface::selection(id, child, place)` paints glass at the box `place` answers each frame, for a highlight that slides between items, as a tab track's does.
