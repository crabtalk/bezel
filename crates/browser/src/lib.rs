//! Platform web pages hosted in GPUI windows.
//!
//! macOS participates in native/GPU scene composition, including content masks
//! and overlay stacking. Windows imports WebView2 capture textures. On the web,
//! [`Frame`] hosts an iframe above the canvas. Native browsing is unavailable on
//! Linux and iOS: a [`WebView`] there reports [`WebViewEvent::Error`] and stays
//! disabled.

#[cfg(target_family = "wasm")]
mod frame;
mod host;
mod page;
mod scheme;
mod store;
mod view;

#[cfg(target_family = "wasm")]
pub use frame::Frame;
pub use scheme::{Request, Response};
pub use store::{DataStore, Usage};
pub use view::{
    ConsoleLevel, ConsoleMessage, EvalError, LoadState, Presentation, Viewport, WebView,
    WebViewEvent,
};
