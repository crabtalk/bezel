//! The showcase tour in a window: `showcase` plays it, `--record out.mov` films
//! the window as it plays, and `--render out.mp4` draws it offscreen with no
//! window at all. `--still 12.5 out.png` draws the one frame 12.5 seconds in.
//! Each quits when it is done.

#[cfg(target_os = "macos")]
mod record;
mod render;

use gallery::{TRAFFIC_LIGHT_X, TRAFFIC_LIGHT_Y};
use gpui::{
    App, AppContext as _, Bounds, TitlebarOptions, WindowBounds, WindowOptions, point, px, size,
};
use showcase::Showcase;
use std::{path::PathBuf, time::Duration};
use theme::appearance::{self, AppearanceMode};

/// How long the window gets on screen before the tour starts.
const SETTLE: Duration = Duration::from_secs(1);

/// What the command line asks for.
#[derive(Default)]
struct Args {
    /// Record the window to this movie as the tour plays. macOS only.
    record: Option<PathBuf>,
    /// Render the tour offscreen into this movie, opening no window.
    render: Option<PathBuf>,
    /// Render only the frame this many seconds in, into a picture at `render`.
    still: Option<f32>,
}

impl Args {
    fn parse() -> Self {
        let mut parsed = Self::default();
        let mut args = std::env::args().skip(1);
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--record" => parsed.record = args.next().map(PathBuf::from),
                "--render" => parsed.render = args.next().map(PathBuf::from),
                "--still" => {
                    parsed.still = args.next().and_then(|seconds| seconds.parse().ok());
                    parsed.render = args.next().map(PathBuf::from);
                }
                other => eprintln!("showcase: ignoring {other}"),
            }
        }
        parsed
    }
}

fn main() {
    let Args {
        record,
        render,
        still,
    } = Args::parse();
    gpui_platform::application().run(move |cx: &mut App| {
        if let Err(err) = ui::init(AppearanceMode::Dark, cx) {
            eprintln!("FONT REGISTRATION FAILED: {err:?}");
        }
        gallery::init(cx);
        if let Some(path) = render {
            cx.spawn(async move |cx| {
                if let Err(error) = render::render(&path, still, cx).await {
                    eprintln!("render: {error:#}");
                }
                cx.update(|cx| cx.quit());
            })
            .detach();
            return;
        }
        let bounds = Bounds::centered(None, size(px(1000.0), px(700.0)), cx);
        let opened = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    appears_transparent: true,
                    traffic_light_position: Some(point(px(TRAFFIC_LIGHT_X), px(TRAFFIC_LIGHT_Y))),
                    ..Default::default()
                }),
                is_resizable: false,
                ..Default::default()
            },
            |window, cx| {
                appearance::observe_window(window, cx).detach();
                cx.new(Showcase::new)
            },
        );
        cx.spawn(async move |cx| {
            let started = async {
                let window = opened.await?;
                cx.background_executor().timer(SETTLE).await;
                window.update(cx, |showcase, window, cx| {
                    #[cfg(target_os = "macos")]
                    let recording = record
                        .map(|path| record::Recording::start(window, &path))
                        .transpose()?;
                    #[cfg(not(target_os = "macos"))]
                    {
                        let _ = window;
                        anyhow::ensure!(record.is_none(), "--record is macOS only");
                    }
                    showcase.play_tour(
                        move |cx| {
                            cx.spawn(async move |cx| {
                                #[cfg(target_os = "macos")]
                                if let Some(recording) = recording
                                    && let Err(error) = recording.stop().await
                                {
                                    eprintln!("recording: {error:#}");
                                }
                                cx.update(|cx| cx.quit());
                            })
                            .detach();
                        },
                        cx,
                    );
                    anyhow::Ok(())
                })?
            };
            // A take that cannot start says why and ends, rather than leaving
            // a window that waits for nothing.
            if let Err(error) = started.await {
                eprintln!("tour: {error:#}");
                cx.update(|cx| cx.quit());
            }
        })
        .detach();
        cx.activate(true);
    });
}
