//! The tour: the showcase driven along a fixed timeline, the same on every take,
//! for the video `--record` films and `--render` draws.
//!
//! Each [`Step`] holds for its time. A cue that moves something eases it across
//! that time on [`motion::EASE_IN_OUT`]; the rest happen at the step's start.
//! The tour moves in frames of [`FPS`], whether a clock or a renderer asks for
//! the next one.

use crate::{Scene, Showcase, Showing};
use gpui::{App, AsyncApp, Context, SharedString, WeakEntity};
use std::time::Duration;
use theme::{AppExt as _, Brand, Theme, Tint, appearance::AppearanceMode};

/// The tour's frame rate.
pub const FPS: u64 = 60;

/// What one step of the tour does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cue {
    /// Shows one of the showcase's own scenes.
    Scene(Scene),
    /// Shows the gallery's page with this rail key.
    Page(&'static str),
    /// Shows a caption over the frame, or takes it down.
    Caption(Option<&'static str>),
    /// Pins the appearance.
    Mode(AppearanceMode),
    /// Turns the brand's glass on or off.
    Glass(bool),
    /// Eases the brand to a grey hue and chroma, an accent chroma on the same
    /// hue, and a base radius.
    Style {
        hue: f32,
        grey: f32,
        accent: f32,
        radius: f32,
    },
}

/// A cue and how long the tour stays on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Step {
    pub cue: Cue,
    pub ms: u64,
}

const fn step(cue: Cue, ms: u64) -> Step {
    Step { cue, ms }
}

/// The tour, in order.
pub const TOUR: &[Step] = &[
    step(Cue::Mode(AppearanceMode::Dark), 0),
    step(Cue::Scene(Scene::Inbox), 0),
    step(
        Cue::Caption(Some("bezel: SwiftUI-lean components for gpui")),
        3500,
    ),
    step(Cue::Scene(Scene::Settings), 0),
    step(
        Cue::Caption(Some("Style flows through the environment")),
        800,
    ),
    step(
        Cue::Style {
            hue: 257.0,
            grey: 0.04,
            accent: 0.17,
            radius: 6.0,
        },
        1500,
    ),
    step(
        Cue::Style {
            hue: 25.0,
            grey: 0.035,
            accent: 0.19,
            radius: 14.0,
        },
        2000,
    ),
    step(
        Cue::Style {
            hue: 150.0,
            grey: 0.03,
            accent: 0.16,
            radius: 4.0,
        },
        2000,
    ),
    step(Cue::Caption(Some("Light and dark, one switch")), 0),
    step(Cue::Mode(AppearanceMode::Light), 1800),
    step(Cue::Mode(AppearanceMode::Dark), 1600),
    step(
        Cue::Style {
            hue: 150.0,
            grey: 0.0,
            accent: 0.0,
            radius: Theme::BASE_RADIUS,
        },
        800,
    ),
    step(Cue::Scene(Scene::Player), 0),
    step(
        Cue::Caption(Some("Liquid Glass is a setting, not a widget")),
        2500,
    ),
    step(Cue::Glass(false), 1500),
    step(Cue::Glass(true), 2500),
    step(Cue::Caption(Some("A whole UI library, every page live")), 0),
    step(Cue::Page("buttons"), 900),
    step(Cue::Page("table"), 1000),
    step(Cue::Page("tree"), 900),
    step(Cue::Page("tabs"), 900),
    step(Cue::Page("color-picker"), 1000),
    step(Cue::Page("charts"), 1200),
    step(Cue::Page("mermaid-flowchart"), 1200),
    step(Cue::Page("canvas"), 1200),
    step(Cue::Page("syntax"), 1100),
    step(Cue::Page("agent-activity"), 1300),
    step(Cue::Page("agent-diff"), 1300),
    step(Cue::Scene(Scene::Inbox), 0),
    step(
        Cue::Caption(Some("bezel 0.3 · crates.io/crates/bezel")),
        3500,
    ),
    step(Cue::Caption(None), 500),
];

/// A cue that eases: writes the value `t` of the way from where it started.
type Ease = Box<dyn Fn(&mut Showcase, f32, &mut Context<Showcase>)>;

/// Where the tour is: the step under way, its frame, and its easing.
#[derive(Default)]
pub struct Playhead {
    next: usize,
    frame: u64,
    frames: u64,
    ease: Option<Ease>,
}

impl Showcase {
    /// Plays [`TOUR`] at [`FPS`], then runs `done`.
    pub fn play_tour(&mut self, done: impl FnOnce(&mut App) + 'static, cx: &mut Context<Self>) {
        let frame = Duration::from_secs(1) / FPS as u32;
        self.tour = Some(
            cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
                let mut playhead = Playhead::default();
                while let Ok(true) =
                    this.update(cx, |view, cx| view.advance_tour(&mut playhead, cx))
                {
                    cx.background_executor().timer(frame).await;
                }
                cx.update(done);
            }),
        );
    }

    /// Moves the tour on one frame. `false` once it has ended.
    pub fn advance_tour(&mut self, playhead: &mut Playhead, cx: &mut Context<Self>) -> bool {
        while playhead.frame >= playhead.frames {
            let Some(step) = TOUR.get(playhead.next) else {
                return false;
            };
            playhead.next += 1;
            playhead.ease = self.cue(step.cue, cx);
            playhead.frame = 0;
            playhead.frames = step.ms * FPS / 1000;
            if playhead.frames == 0
                && let Some(ease) = &playhead.ease
            {
                ease(self, 1.0, cx);
            }
        }
        playhead.frame += 1;
        self.frame += 1;
        if let Some(ease) = &playhead.ease {
            let t = playhead.frame as f32 / playhead.frames as f32;
            ease(self, motion::EASE_IN_OUT.eval(t), cx);
        }
        cx.notify();
        true
    }

    /// Does what `cue` does at once, and answers the easing it runs over its
    /// step, if it has one.
    fn cue(&mut self, cue: Cue, cx: &mut Context<Self>) -> Option<Ease> {
        match cue {
            Cue::Scene(scene) => {
                self.showing = Showing::Scene(scene);
                None
            }
            Cue::Page(key) => {
                self.gallery
                    .update(cx, |gallery, cx| gallery.show(key, None, cx));
                self.showing = Showing::Gallery;
                None
            }
            Cue::Caption(text) => {
                self.caption = text.map(SharedString::from);
                None
            }
            Cue::Mode(mode) => {
                cx.set_appearance_mode(mode);
                None
            }
            Cue::Glass(glass) => {
                let brand = cx.brand();
                cx.set_brand(Brand { glass, ..brand });
                None
            }
            Cue::Style {
                hue,
                grey,
                accent,
                radius,
            } => {
                let from = cx.brand();
                Some(Box::new(move |_, t, cx| {
                    let lerp = motion::phase::lerp;
                    let at = lerp(from.tint.hue, hue, t);
                    cx.set_brand(Brand {
                        tint: Tint::new(at, lerp(from.tint.chroma, grey, t)),
                        accent: Tint::new(at, lerp(from.accent.chroma, accent, t)),
                        radius: lerp(from.radius, radius, t),
                        ..from
                    });
                }))
            }
        }
    }
}
