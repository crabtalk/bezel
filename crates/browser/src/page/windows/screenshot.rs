use anyhow::{Context as _, Result};
use base64::{Engine as _, prelude::BASE64_STANDARD};
use gpui::{BackgroundExecutor, RenderImage};
use image::ImageFormat;
use serde::Deserialize;
use std::{cell::Cell, rc::Rc, sync::Arc};
use webview2_com::{
    CallDevToolsProtocolMethodCompletedHandler, Microsoft::Web::WebView2::Win32::ICoreWebView2,
};
use windows::core::w;

/// What `Page.captureScreenshot` answers: a PNG in base64.
#[derive(Deserialize)]
struct Screenshot {
    data: String,
}

impl Screenshot {
    fn decode(answer: &str) -> Result<Arc<RenderImage>> {
        let Self { data } = serde_json::from_str(answer)?;
        let png = BASE64_STANDARD.decode(data)?;
        let mut image = image::load_from_memory_with_format(&png, ImageFormat::Png)
            .context("decode the page's picture")?
            .into_rgba8();
        for pixel in image.pixels_mut() {
            pixel.0.swap(0, 2);
        }
        Ok(Arc::new(RenderImage::new([image::Frame::new(image)])))
    }
}

/// Asks the engine to draw `web` again as its document stands, and hands that
/// picture to `done`, at the page's device pixels.
pub(super) fn take(
    web: &ICoreWebView2,
    done: crate::page::SnapshotDone,
    executor: &BackgroundExecutor,
) {
    let done = Rc::new(Cell::new(Some(done)));
    let fail = done.clone();
    let executor = executor.clone();
    let handler =
        CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |status, answer| {
            let Some(done) = done.take() else {
                return Ok(());
            };
            match status {
                Ok(()) => executor
                    .spawn(async move {
                        done(
                            Screenshot::decode(&answer)
                                .map_err(|error| format!("WebView2 snapshot: {error:#}")),
                        )
                    })
                    .detach(),
                Err(error) => done(Err(format!("WebView2 snapshot: {error}"))),
            }
            Ok(())
        }));
    let asked = unsafe {
        web.CallDevToolsProtocolMethod(
            w!("Page.captureScreenshot"),
            w!(r#"{"format":"png","optimizeForSpeed":true}"#),
            &handler,
        )
    };
    if let Err(error) = asked
        && let Some(done) = fail.take()
    {
        done(Err(format!("WebView2 snapshot: {error}")));
    }
}
