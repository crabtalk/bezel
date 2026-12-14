//! The showcase: the tour the README's video is made of, played over bezel's
//! own app screens and the gallery.

use crate::wallpaper::Wallpaper;
use gallery::Gallery;
use gpui::{
    AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, SharedString,
    Styled as _, Task, Window, div, prelude::FluentBuilder as _, px,
};
use theme::{Glass, SurfaceStyle, TextStyle, Theme, Typeset as _};
use ui::surface;

pub mod scene;
pub mod tour;
mod wallpaper;

pub use scene::Scene;

/// What the showcase is showing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Showing {
    Scene(Scene),
    /// The gallery, at whatever page the tour last opened.
    Gallery,
}

pub struct Showcase {
    gallery: Entity<Gallery>,
    showing: Showing,
    /// What the tour says over the frame.
    caption: Option<SharedString>,
    /// Frames played since the tour began: the clock everything moving in a
    /// scene is drawn from, so every take draws the same frames.
    frame: u64,
    tour: Option<Task<()>>,
}

impl Showcase {
    /// Needs `gallery::init`.
    pub fn new(cx: &mut Context<Self>) -> Self {
        Self {
            gallery: cx.new(Gallery::new),
            showing: Showing::Scene(Scene::Inbox),
            caption: None,
            frame: 0,
            tour: None,
        }
    }

    /// Seconds into the tour.
    fn seconds(&self) -> f32 {
        self.frame as f32 / tour::FPS as f32
    }
}

impl Render for Showcase {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = Theme::of(cx).clone();
        let seconds = self.seconds();
        div()
            .relative()
            .size_full()
            .overflow_hidden()
            .bg(theme.bg)
            .map(|root| match self.showing {
                Showing::Scene(scene) => root.child(scene.render(seconds, &theme, cx)),
                // The gallery's window chrome is translucent where the theme
                // has vibrancy on, over the blurred wallpaper.
                Showing::Gallery => root
                    .child(Wallpaper {
                        seconds,
                        behind_window: true,
                    })
                    .child(self.gallery.clone()),
            })
            .when_some(self.caption.clone(), |root, caption| {
                root.child(
                    div()
                        .absolute()
                        .bottom(px(28.0))
                        .left_0()
                        .right_0()
                        .flex()
                        .justify_center()
                        .child(surface::of(
                            "caption",
                            SurfaceStyle::Glass(Glass::Regular),
                            move |theme, _, _| {
                                div()
                                    .px(px(22.0))
                                    .py(px(10.0))
                                    .rounded_full()
                                    .text_style(TextStyle::Title2)
                                    .text_color(theme.text)
                                    .child(caption)
                            },
                        )),
                )
            })
    }
}
