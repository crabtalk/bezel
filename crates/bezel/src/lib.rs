//! bezel — the whole library behind one dependency.
//!
//! Each layer stays a crate of its own and is re-exported here as a peer
//! namespace, so the paths read the same whichever way you depend:
//!
//! ```ignore
//! use bezel::{motion, theme::Theme, ui::widgets};
//! ```
//!
//! # gpui
//!
//! [`gpui`] is re-exported. A consumer that depends on its own copy of gpui
//! alongside bezel can end up with a second copy in the graph: two incompatible
//! type universes whose failure is a trait-bound error at best and, at worst, a
//! window that paints shapes but no text, one text system holding the fonts
//! while the other draws the frame. Every path through `bezel::gpui` names the
//! one copy.
//!
//! # What it carries
//!
//! `markdown`, `syntax` and `terminal` are not re-exported; a consumer names
//! them itself. `markdown::AppExt::set_highlighter` takes any
//! `fn(&str, &str)`, `syntax` among them. The facade builds for
//! `wasm32-unknown-unknown`.
//!
//! `icons` is re-exported with all of its categories. An app that wants fewer
//! depends on `bezel-icons` directly and names the categories it paints.
//!
//! Font gates: `geist-sans`, `geist-mono` and `geist-weights`, all off by
//! default and forwarded to `ui`.

pub use agent;
pub use icons;
pub use motion;
pub use theme;
pub use ui;

/// The gpui these components are built against.
pub use gpui;

/// The platform backend, under the `platform` feature: `application()` and the
/// `Platform` for the target being built. gpui's `Application` is built only
/// `with_platform`, so a native window needs this crate, at the version of
/// [`gpui`] above.
#[cfg(feature = "platform")]
pub use gpui_platform;
