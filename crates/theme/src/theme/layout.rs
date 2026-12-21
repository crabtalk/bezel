//! Layout constants. Numbers drive layout, colors are paint: these live as
//! plain numbers and never depend on which color is painted.

use std::sync::atomic::{AtomicU32, Ordering};

use gpui::{Styled, px};

use crate::theme::{
    Theme,
    typography::{TextStyle, Typeset},
};

/// A control's size — SwiftUI's `ControlSize`. A closed pair, not a scale: the
/// two that ship are the row of a form and the chip on an overlay.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControlSize {
    /// The chip: `Callout` on a `control_radius` corner.
    Small,
    /// The form row: `Body` on a `button_radius` corner.
    Regular,
}

impl ControlSize {
    /// The type role the size paints at, which decides the rest.
    pub const fn text(self) -> TextStyle {
        match self {
            ControlSize::Small => TextStyle::Callout,
            ControlSize::Regular => TextStyle::Body,
        }
    }

    /// Height: the measured platform control, which [`Self::pad_y`] is then the
    /// remainder of.
    pub const fn height(self) -> f32 {
        match self {
            ControlSize::Small => Theme::CONTROL_HEIGHT_SMALL,
            ControlSize::Regular => Theme::BUTTON_HEIGHT,
        }
    }

    pub const fn pad_x(self) -> f32 {
        match self {
            ControlSize::Small => 8.0,
            ControlSize::Regular => 12.0,
        }
    }

    /// What the height has left over its role's line box, halved. Derived
    /// rather than stored: the pair drifted once already, when the line box
    /// moved off gpui's phi and the two heights stayed where phi had put them.
    pub const fn pad_y(self) -> f32 {
        (self.height() - self.text().line_height()) / 2.0
    }

    pub fn radius(self) -> f32 {
        match self {
            ControlSize::Small => Theme::control_radius(),
            ControlSize::Regular => Theme::button_radius(),
        }
    }
}

/// The size ladder, on anything styled — SwiftUI's `.controlSize(..)`, and
/// [`Typeset`]'s shape for the metrics that come with a type role.
///
/// It carries horizontal padding, so a control whose width is its height
/// instead (an icon button) is not one of these.
pub trait Sizing: Styled + Sized {
    fn control_size(self, size: ControlSize) -> Self {
        self.min_h(px(size.height()))
            .px(px(size.pad_x()))
            .py(px(size.pad_y()))
            .rounded(px(size.radius()))
            .text_style(size.text())
    }
}

impl<E: Styled> Sizing for E {}

/// The branded base radius behind [`Theme::radius`], as raw `f32` bits.
static BASE: AtomicU32 = AtomicU32::new(Theme::BASE_RADIUS.to_bits());

/// Point the radius accessors at a base. Called by
/// [`Theme::install`](crate::theme::Theme::install).
pub(crate) fn set_base_radius(radius: f32) {
    BASE.store(radius.to_bits(), Ordering::Relaxed);
}

impl Theme {
    // ---- numbers drive layout (px) ----
    /// The alpha [`Brand::vibrancy_alpha`](crate::Brand::vibrancy_alpha) starts from.
    /// Matched by eye to a reference Electron app's dark glass: its scrim is
    /// 0.76 over `hsl(0 0% 3%)`, but sits on the `under-window` vibrancy
    /// MATERIAL, which pre-darkens the blur; a bare backdrop blur has no such
    /// layer, so ours runs heavier to land on the same perceived tone.
    ///
    /// A coverage, not a switch: whether a window has a material behind it at
    /// all is [`behind_window_blending`](crate::behind_window_blending).
    pub const VIBRANCY_ALPHA: f32 = 0.80;
    /// The radius [`Brand::window_blur`](crate::Brand::window_blur) starts
    /// from: gpui's own default for a `Blurred` window.
    pub const WINDOW_BLUR: f32 = 60.0;
    /// Main-panel header height (the reference `h-11`) — in-card headers (changes pane).
    pub const HEADER_HEIGHT: f32 = 44.0;
    /// The unified window titlebar (traffic lights + cluster + tabs). Content
    /// rides [`Self::TITLEBAR_TOP_PAD`] lower than center so the air above
    /// matches the perceived gap to the inset card below (border + card body).
    pub const TITLEBAR_HEIGHT: f32 = 38.0;
    /// Downward shift of titlebar content within the bar.
    pub const TITLEBAR_TOP_PAD: f32 = 2.0;
    /// Leading room the macOS traffic lights need where AppKit puts them —
    /// zed's `TRAFFIC_LIGHT_PADDING` on the macOS 26 SDK (71.0 before it), and
    /// the same 78 `../desktop` measured for its Tauri window. An app that
    /// *moves* the lights with `TitlebarOptions::traffic_light_position` owns
    /// this number too.
    pub const TRAFFIC_LIGHT_INSET: f32 = if cfg!(target_os = "macos") { 78.0 } else { 0.0 };
    /// One caption button — minimize, maximize, close — where the app paints
    /// them itself. Windows' own metric; the height is the bar's.
    pub const CAPTION_BUTTON_WIDTH: f32 = 46.0;
    /// The band a client-decorated window keeps outside its content: the
    /// resize target on all four edges, and the room its shadow falls in.
    ///
    /// Handed to `Window::set_client_inset`, so the compositor's own resize
    /// area and the one `bezel::ui::window` hit-tests are the same band.
    pub const CLIENT_INSET: f32 = 10.0;
    /// The coverage [`Brand::content_opacity`](crate::Brand::content_opacity)
    /// starts from.
    pub const CONTENT_OPACITY: f32 = crate::Material::Thick.opacity();
    /// The chrome between a floating `bezel::ui::window::content` card and the
    /// window's edge, and between two such cards.
    pub const CONTENT_INSET: f32 = 8.0;
    /// Reserved status strip under the content outlet (the reference `h-6`) — the
    /// WorkingIndicator row; reserving it keeps the composer from shifting.
    pub const STATUS_STRIP_HEIGHT: f32 = 24.0;
    /// Height of the gradient that fades the transcript into the panel
    /// background at its bottom edge. The transcript's last row must pad
    /// itself past this band so settled content (message text, the
    /// hover-revealed timestamp) never sits inside the fade when scrolled
    /// to the bottom.
    pub const TRANSCRIPT_FADE_BAND: f32 = 24.0;
    /// Button, text field and select-trigger height. Measured 2026-09-01:
    /// `NSButton`, `NSTextField` and `NSPopUpButton` all report 24 at
    /// `.regular` — `Body`'s 16pt line box with 4 above and below. On iOS
    /// 26.5, 2026-11-29: `UIButton` at `.medium` reports 34⅓ and a rounded
    /// `UITextField` 34.
    pub const BUTTON_HEIGHT: f32 = if cfg!(target_os = "ios") { 34.0 } else { 24.0 };
    /// The same controls at `.small`; `UIButton` at `.small` on iOS.
    pub const CONTROL_HEIGHT_SMALL: f32 = if cfg!(target_os = "ios") { 28.0 } else { 20.0 };
    /// Button, text field and select-trigger radius — the crate's most-used
    /// corner after the derived ones, and unnamed until the concentric pass
    /// separated the eight sites that *chose* 8.0 from the ones that only
    /// arrived at it as `12 − 4`.
    ///
    /// Every other corner is a ratio of this one, so
    /// [`Brand::radius`](crate::Brand::radius) moves the whole set together.
    pub const BASE_RADIUS: f32 = 8.0;

    /// Message bubble corner radius.
    pub fn bubble_radius() -> f32 {
        Self::radius(2.0)
    }
    /// Floating-surface corner radius — popovers, menus, the command palette,
    /// group boxes.
    ///
    /// A glass surface paints this on its border **and** hands the same number
    /// to `bezel::ui::surface`'s backdrop blur. The two must agree: a blur cut
    /// to a different radius frosts square corners outside a round border, and
    /// it shows only on glass and only at the corners. So the radius is named
    /// once and read at both ends, rather than written twice sixty lines apart
    /// — which is how three independent `12.0`s came to exist here.
    pub fn surface_radius() -> f32 {
        Self::radius(1.5)
    }
    /// Panel / card corner radius.
    pub fn panel_radius() -> f32 {
        Self::radius(1.25)
    }
    /// Button, text field and select-trigger radius. A 24pt push button and
    /// text field round at 6pt on macOS 26.6 (2026-12-21).
    pub fn button_radius() -> f32 {
        Self::radius(0.75)
    }
    /// Small control radius (chips, tags, steppers) — a size down from
    /// [`Self::button_radius`], for things that sit inside a control rather
    /// than being one. A 20pt small push button rounds at 5pt on macOS 26.6
    /// (2026-12-21).
    pub fn control_radius() -> f32 {
        Self::radius(0.625)
    }

    /// A corner as a multiple of the branded base radius.
    ///
    /// Read from a process-wide mirror rather than the theme global for the
    /// reason [`current_appearance`](crate::paint::current_appearance) is: the
    /// element builders that round a corner are free functions with no `cx` in
    /// scope, and a radius is one number for the whole app.
    fn radius(ratio: f32) -> f32 {
        f32::from_bits(BASE.load(Ordering::Relaxed)) * ratio
    }

    /// The concentric child of a surface: a row inset by `inset` inside a
    /// container of radius `outer` keeps its corners parallel to the
    /// container's, rather than looking pasted onto it.
    ///
    /// This is SwiftUI's `ContainerRelativeShape` rule done as arithmetic. gpui
    /// has no container shape to inherit at paint time, so the relationship is
    /// stated where the child is *defined* instead of resolved at runtime —
    /// which means a container that changes its padding carries its rows with
    /// it, and the derived value never becomes a constant of its own.
    pub const fn inset_radius(outer: f32, inset: f32) -> f32 {
        if outer > inset { outer - inset } else { 0.0 }
    }
    /// The gap between siblings. Measured on macOS 26, 2026-08-31:
    /// `NSStackView().spacing`, visual format's `-`, and
    /// `constraint(equalToSystemSpacingAfter:multiplier: 1)` all report 8, and
    /// `equalToSystemSpacingAfter` reports 8 on iOS 26.5, 2026-11-29.
    ///
    /// Carried by `ui::stack::row` and `ui::stack::column`, so a call site
    /// that wants the standard gap writes no number at all — SwiftUI's shape,
    /// where `VStack(spacing:)` takes the system's when given nothing.
    pub const SPACE: f32 = 8.0;
    /// The margin from content to its container's edge. Same measurement,
    /// visual format's `|-`. On iOS 26.5, 2026-11-29: a window's root view
    /// reports 16 leading and trailing `directionalLayoutMargins`.
    pub const CONTENT_MARGIN: f32 = if cfg!(target_os = "ios") { 16.0 } else { 20.0 };
    /// From a column's edge to the glyph of the control at the end of a row,
    /// measured to the glyph rather than the button. Mirrored at the trailing
    /// end.
    pub const EDGE: f32 = 12.0;
}
