//! Renders the showcase tour offscreen, a frame at a time, into a movie
//! through `ffmpeg`, which must be on the `PATH`.
//!
//! The frames are drawn offscreen, where the window server composites
//! nothing: glass is bezel's shader glass, and the window has no frame.

use anyhow::{Context as _, Result, ensure};
use gpui::{AppContext as _, AsyncApp, Context, Entity, IntoElement, Render, Window, px, size};
use showcase::{
    Showcase,
    tour::{FPS, Playhead},
};
use std::{
    io::Write as _,
    path::Path,
    process::{Command, Stdio},
};

/// The frame, in points.
const WIDTH: f32 = 1000.0;
const HEIGHT: f32 = 700.0;
/// Pixels per point.
const SCALE: f32 = 2.0;

/// The showcase, shown in the hidden window each frame is drawn in.
struct Shot(Entity<Showcase>);

impl Render for Shot {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.0.clone()
    }
}

/// Plays the tour into an H.264 movie at `path`, or, given `still`, into a
/// picture of the one frame that many seconds in.
pub async fn render(path: &Path, still: Option<f32>, cx: &mut AsyncApp) -> Result<()> {
    let showcase = cx.update(|cx| cx.new(Showcase::new));
    let (width, height) = ((WIDTH * SCALE) as u32, (HEIGHT * SCALE) as u32);
    let mut ffmpeg = Command::new("ffmpeg")
        .args([
            "-y",
            "-loglevel",
            "error",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgba",
        ])
        .args(["-s", &format!("{width}x{height}"), "-r", &FPS.to_string()])
        .args(["-i", "-"])
        .args(match still {
            Some(_) => &["-frames:v", "1"][..],
            None => &["-c:v", "libx264", "-pix_fmt", "yuv420p", "-crf", "16"][..],
        })
        .arg(path)
        .stdin(Stdio::piped())
        .spawn()
        .context("starting ffmpeg")?;
    let mut input = ffmpeg.stdin.take().context("ffmpeg took no input")?;
    let mut playhead = Playhead::default();
    let skip = still.map_or(0, |seconds| (seconds * FPS as f32) as u64);
    let mut played = 0;
    while showcase.update(cx, |showcase, cx| showcase.advance_tour(&mut playhead, cx)) {
        played += 1;
        if played <= skip {
            continue;
        }
        let shown = showcase.clone();
        let frame = cx
            .update(|cx| {
                cx.render_view_to_image(size(px(WIDTH), px(HEIGHT)), SCALE, move |_, _| Shot(shown))
            })?
            .await?;
        ensure!(
            (frame.width(), frame.height()) == (width, height),
            "a frame came out {}x{}",
            frame.width(),
            frame.height()
        );
        input.write_all(frame.as_raw())?;
        if still.is_some() {
            break;
        }
    }
    ensure!(played > skip, "the tour ends before {skip} frames");
    drop(input);
    ensure!(ffmpeg.wait()?.success(), "ffmpeg failed");
    Ok(())
}
