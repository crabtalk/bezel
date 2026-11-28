//! The terminal component: an `alacritty_terminal`-backed emulator — bytes in,
//! grid out — and the gpui element that paints the grid against the theme.
//!
//! The PTY itself is the host's job: this crate owns the escape-sequence state
//! machine and the paint, nothing else. An iOS app cannot start a process, so
//! there the bytes come from a remote session.

pub mod emulator;
mod glyph;
mod iterm;
pub mod kitty;
mod media;
mod pixels;
mod placeholder;
pub mod scanner;
mod sixel;
pub mod view;
