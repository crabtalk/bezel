---
name: bezel
description: Build native GUI apps in Rust with bezel, the gpui component library (bezel, bezel-gpui, bezel-ui, bezel-theme, bezel-motion, bezel-icons, bezel-markdown, bezel-editor, bezel-terminal). Use when adding or styling UI in a gpui app, choosing a bezel component, theming with Brand/Tint, or when a bezel/gpui build fails to link or paints no text. Triggers on `bezel`, `gpui`, `Theme::of(cx)`, `theme.button`, `ui::widgets`, `bezel.gallery`.
---

# bezel

A gpui component library, SwiftUI-lean. Style flows through the environment —
components read `Theme::of(cx)` at paint time. There are no color, font or size
parameters, and that is the thing to internalise before writing a call.

## Read the page before writing the call

A page gives the common call and the caveats a caller must uphold; it lists no
signatures. Get those from the crate source or its docs.rs page. Signatures are
wrong to guess.

The pages ship inside the `bezel` crate, at the version the project builds
against. Cargo finds them for a registry, git or path dependency alike:

```sh
docs=$(cargo metadata --format-version 1 \
  | jq -r '.packages[] | select(.name == "bezel") | .manifest_path' \
  | xargs dirname)/docs
grep -m1 '^description:' "$docs"/*.md   # the index, one line per page
cat "$docs/<slug>.md"                     # one page
```

Outside a project, the same pages are at `https://bezel.gallery/docs/<slug>.md`,
indexed by `https://bezel.gallery/llms.txt` and joined in
`https://bezel.gallery/llms-full.txt`. Those follow the latest release.

Slugs by group — read the one you need:

- **Style** theme, color, typography, layout, material
- **Motion** motion-curves, motion-catalog
- **Assets** icons
- **Input** buttons, text-field, textarea, select, combobox, checkbox-radio, toggle, toggle-group, slider, date-picker
- **Menus** menu, context-menu, palette, menubar
- **Presentation** dialog, sheet, tooltip, hover-card
- **Layout** group-box, tabs, nav-row, collapsible, split, titlebar, control-bar, floating
- **Data** scroll-area, follow, table, tree, virtual-list
- **Content** badge, tag, avatar, breadcrumb, pagination, empty-state, skeleton
- **Status** progress, status-dot, alerts, step-row, loaders, stats
- **Editor** editor, document, selectable-text, ribbon, markdown, syntax
- **Diagrams** canvas, charts, mermaid, and a `mermaid-<type>` page per diagram type
- **Automation** automation
- **Agent** agent-activity, agent-tools, agent-composer, agent-transcript, agent-diff, agent-terminal, browser, agent-orbs, agent-avatar

With the sources checked out, `crates/ui/src/` is the truth and
`cargo run -p gallery` shows every component live.

## The dependency line

```toml
[dependencies]
bezel = "0.2"
gpui = { package = "bezel-gpui", version = "0.3" }
gpui_platform = { package = "bezel-gpui-platform", version = "0.3", features = ["font-kit"] }
```

Three, not one: `actions!` expands to literal `gpui::` paths, and the facade
re-exports gpui but not the platform backend. The `package` rename is what keeps
those paths resolving. `gpui`, `gpui_platform` and `gpui_web` must be the **same**
version. Never write a plain `gpui = "0.2"` beside bezel — see Traps.

`markdown`, `syntax`, `blocks` and `terminal` are peer crates an app names
itself (`bezel-markdown`, …); the facade deliberately does not carry them.

## Bootstrap

One call before the first window, and the window's options from the theme:

```rust
gpui_platform::application().run(|cx: &mut App| {
    // cx.set_brand(..) goes here, before init.
    ui::init(AppearanceMode::System, cx).ok();  // fonts, appearance, every component's keys
    cx.set_menus(vec![Menu::new("app").items([MenuItem::action("Quit", Quit)])]);
    let bounds = Bounds::centered(None, size(px(520.0), px(360.0)), cx);
    let opts = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        ..Theme::of(cx).window_options()  // background and blur, from Brand::vibrancy
    };
    cx.open_window(opts, |window, cx| {
        theme::appearance::observe_window(window, cx).detach();  // follows light/dark
        cx.new(Root::new)
    }).unwrap();
    cx.activate(true);
});
```

The root view paints the window's background itself (`.bg(theme.bg)`, or
`theme.window_bg()` on a translucent window). `apps/hello` in the repo is this
and nothing else — the smallest correct consumer.

## Pick your path

1. **Compose shipped components** — a settings page, a form, a sidebar. Find
   each piece in the index and read its page. Most work is this path.
2. **Build a component bezel does not ship.** Build it from the same pieces
   (`Theme` tokens, `ui::stack`, `focus::pressable`, `surface`) under the rules
   below, and give every control an id, a role and a name so
   [`ui::automation`](#check-a-running-window) can find it. If it is generic,
   it belongs in bezel: say so (see the last section).

Before writing any of these by hand, read the page for what bezel ships:

| about to write | read |
| --- | --- |
| a clickable `div` styled as a button | `buttons` |
| a row of tabs, or a segmented control | `tabs`, `toggle-group` |
| a text input | `text-field`, `textarea` |
| a dropdown, a picker | `select`, `combobox`, `date-picker` |
| a right-click or overflow menu | `context-menu`, `menu` |
| something over the window | `dialog`, `sheet`, `tooltip`, `hover-card` |
| a long list, a table, a tree | `virtual-list`, `table`, `tree` |
| resizable panes | `split`, `docking` |
| a switch, a checkbox, a slider | `toggle`, `checkbox-radio`, `slider` |

## Write it the way the library is written

1. **No style parameters.** `theme.button("Save", ButtonStyle::Prominent, None)`
   takes no color and no size. Override by chaining gpui modifiers on what comes
   back: `theme.group_box().rounded(px(4.0))`. If you find yourself wanting a
   color argument, you want a chain modifier instead.
2. **Stateless paint is a catalog trait on `Theme`.** Import the group, reach the
   method: `use ui::widgets::{ButtonStyle, Buttons};` → `theme.button(…)`. The
   groups are `Buttons`, `Controls`, `Icons`, `Scaffolding`, `Layout`, `Content`
   and `Status`. Stateful things are entities you hold (`TextField`, `Table`,
   `Orb`, `Palette`).
3. **Interaction is yours.** A widget returns a `gpui::Div`; you attach `.id()`
   and `.on_click()`, and `.role(..)` with `.aria_label(..)` so the control can
   be found by name. bezel never owns your handlers.
4. **Write no numbers.** `ui::stack::row()` already carries the system gap.
   `.gap(px(12.0))` is a deviation, and should read as one. Sizes come from
   `TextStyle` and `ControlSize`, not from `px`.
5. **Motion is named.** Take a spec from the `motion` catalog; no inline
   durations or cubic-beziers.
6. **Theme by `Brand`, not by token.** One hue for greys, one for accent, one
   radius, set before `ui::init`. Lightness is not a knob — that is what
   keeps a rebranded palette at the contrast ratios it was verified at.

## Traps

- **Two gpuis.** Declaring your own `gpui` dependency alongside bezel can put a
  second copy in the graph: two type universes, whose best failure is a trait
  bound error and whose worst is a window that paints shapes but no text. Go
  through the `package = "bezel-gpui"` rename above, or `bezel::gpui`.
- **`Theme::of(cx)` before `ui::init`** — the global is not there yet.
- **A black window.** An opaque window (light mode, or `Vibrancy::Off`) shows
  black wherever the root view paints no background.
- **wasm.** `std::time::Instant` panics on `wasm32-unknown-unknown`; use
  `web-time`. Reach for `bezel-gpui-web` instead of `gpui_platform`, and turn
  bezel's `platform` feature off (it is off by default).
- **Fonts.** `ui::init` registers the bundled faces the enabled `geist-*`
  features carry; with none on, system faces paint. On Linux, missing the
  `geist-weights` faces paints every weight at 400.
- **No menu, no `cmd-q`.** A gpui app gets no menu bar for free.
- **Icon color.** gpui reads an SVG's color off the element's own style and
  paints *nothing* when unset — set it on the glyph, not on the parent.
  `theme.icon(glyph::Search)` carries a tone and a ladder step already;
  `icons::icon(..)` is the bare builder and needs both.
- **Fade keys must be unique.** Two elements sharing one trade hover animations.
- **Native material ids must be unique in the window.** Two glass surfaces or
  selected `surface::Control`s with one id drop the whole frame, reported only
  to the `log`: install a logger, or the window is simply empty. A `Control`
  without an id paints its fill, never glass.

## Check a running window

Read the window's controls instead of taking a screenshot (page
`automation`):

- `window.request_a11y_tree(true)` once, then after a frame
  `ui::automation::Snapshot::of(window)` lists every control's role, name,
  state and actions.
- `ui::automation::act(window, cx, "Save", AccessibleAction::Click, None)`
  acts on one by name.
- `snapshot.problems()` lists the controls nothing can find by name. Assert it
  is empty in each view's test.

## When you are done

1. `cargo clippy --all-targets -- -D warnings` on the crates you changed.
2. Each view you built has a `VisualTestContext` test that opens it, acts on it
   by name and asserts `Snapshot::problems()` is empty.
3. Report each command you ran and its result, anything you could not check,
   and anything a doc page got wrong or left out.

## When bezel is the thing that is wrong

Component missing a case, a doc page whose snippet does not compile, a panic
inside `ui`/`theme` — that is a bug in the library, not something to paper over
in app code. Reduce it to the smallest gpui app that shows it, then open an issue
at https://github.com/crabtalk/bezel/issues with the repro, the bezel and
bezel-gpui versions, the platform, and what you expected. Do not work around it
silently: the workaround is the bug report nobody filed.
