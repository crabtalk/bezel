//! ui — SwiftUI-flavored components for gpui. Reached as `bezel::ui`.
//!
//! Style flows through the environment, never through parameters: components
//! read [`theme::Theme`] (a gpui `Global`) at paint time, the way
//! SwiftUI views read `@Environment`. Motion comes from the named
//! `motion` catalog.

mod app;
pub use app::AppExt;

use std::borrow::Cow;

use gpui::App;

/// The icon set, re-exported so the paths read the same either way
/// (`ui::icons::glyph::Search`). It is a crate of its own because it is
/// declared from an upstream set rather than drawn, and is useful to anyone
/// painting gpui, component library or not.
pub use icons;

pub mod automation;
pub mod color;
pub mod combobox;
pub mod context_menu;
pub mod control_bar;
pub mod cover;
pub mod date;
pub mod docking;
pub mod drag;
pub mod floating;
pub mod focus;
pub mod fonts;
pub mod history;
pub mod hover_card;
pub mod icon_picker;
pub mod input;
pub mod keys;
pub mod list;
pub mod loaders;
pub mod menu;
pub mod menubar;
pub mod multi_select;
pub mod pagination;
pub mod palette;
pub mod pending;
pub mod popover;
pub mod scroll;
mod search;
pub mod split;
pub mod stack;
pub mod stats;
pub mod surface;
pub mod table;
pub mod tabs;
pub mod tiled_image;
pub mod titlebar;
pub mod tooltip;
pub mod tree;
pub mod widgets;
pub mod window;

/// Embedded UI fonts — Geist and Geist Mono (variable), © Vercel Inc.,
/// licensed under the SIL Open Font License 1.1 (https://openfontlicense.org).
/// Bundled so the type ships with the binary instead of depending on what the
/// host system happens to have installed.
#[cfg(feature = "geist-sans")]
static FONT_GEIST: &[u8] = include_bytes!("../assets/fonts/Geist.ttf");
#[cfg(feature = "geist-mono")]
static FONT_GEIST_MONO: &[u8] = include_bytes!("../assets/fonts/GeistMono.ttf");
/// Static Geist weights alongside the variable file: gpui's cosmic-text path
/// (Linux) rasterizes variable fonts at their default instance only — it never
/// applies `wght` coordinates — so medium/semibold/bold text silently paints
/// at 400 with just the variable TTF registered. The statics give the face
/// matcher real 500/600/700 faces (macOS/CoreText applies the variable axis
/// natively and simply never falls through to these).
/// They cover the sans only — Geist Mono ships as the variable file alone, so
/// the cosmic-text path paints every mono weight at 400.
#[cfg(feature = "geist-weights")]
static FONT_GEIST_MEDIUM: &[u8] = include_bytes!("../assets/fonts/Geist-Medium.ttf");
#[cfg(feature = "geist-weights")]
static FONT_GEIST_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/Geist-SemiBold.ttf");
#[cfg(feature = "geist-weights")]
static FONT_GEIST_BOLD: &[u8] = include_bytes!("../assets/fonts/Geist-Bold.ttf");

/// Everything an app does once before its first window: registers the bundled
/// fonts, sets the appearance (`theme::appearance::init`, after any `Brand` or
/// palette the app sets), and [`init_components`]. A font that fails to
/// register is returned after the rest is done; the theme's system fallbacks
/// paint in its place.
pub fn init(mode: theme::appearance::AppearanceMode, cx: &mut App) -> gpui::Result<()> {
    let fonts = register_fonts(cx);
    theme::appearance::init(mode, cx);
    init_components(cx);
    fonts
}

/// The key bindings and globals of the components that have them: focus
/// traversal and activation, text fields, menus, the palette, comboboxes,
/// multi-selects, the icon picker, the date picker, the menubar and trees. Without them a
/// focused component ignores its keys.
pub fn init_components(cx: &mut App) {
    focus::init(cx);
    input::init(cx);
    menu::init(cx);
    palette::init(cx);
    combobox::init(cx);
    multi_select::init(cx);
    icon_picker::init(cx);
    date::init(cx);
    menubar::init(cx);
    tree::init(cx);
}

/// Register the bundled fonts through [`fonts::add`]. Failure is non-fatal:
/// the theme's system fallbacks take over (same families the CSS stack names).
/// With no `geist-*` feature on, it registers nothing and returns `Ok`.
///
/// Your own fonts go through [`fonts::add`] too, and
/// [`theme::Theme::font_sans`] / [`theme::Theme::font_mono`] name which
/// family the components then paint with.
pub fn register_fonts(cx: &App) -> gpui::Result<()> {
    #[allow(unused_mut, reason = "every face below is behind a feature")]
    let mut fonts: Vec<Cow<'static, [u8]>> = Vec::new();
    #[cfg(feature = "geist-sans")]
    fonts.push(Cow::Borrowed(FONT_GEIST));
    #[cfg(feature = "geist-mono")]
    fonts.push(Cow::Borrowed(FONT_GEIST_MONO));
    #[cfg(feature = "geist-weights")]
    fonts.extend([
        Cow::Borrowed(FONT_GEIST_MEDIUM),
        Cow::Borrowed(FONT_GEIST_SEMIBOLD),
        Cow::Borrowed(FONT_GEIST_BOLD),
    ]);
    fonts::add(cx, fonts)
}
