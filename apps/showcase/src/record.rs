//! Records the showcase's window to a movie through ScreenCaptureKit, which
//! captures what the window server composites, the system's glass included.
//!
//! Needs the Screen Recording permission for whatever launched the showcase.

use anyhow::{Context as _, Result, anyhow};
use block2::RcBlock;
use futures::channel::oneshot;
use objc2::{
    AnyThread as _, DefinedClass as _, define_class, msg_send,
    rc::Retained,
    runtime::{NSObject, NSObjectProtocol, ProtocolObject},
};
use objc2_app_kit::NSView;
use objc2_foundation::{NSError, NSString, NSURL};
use objc2_screen_capture_kit::{
    SCContentFilter, SCRecordingOutput, SCRecordingOutputConfiguration, SCRecordingOutputDelegate,
    SCShareableContent, SCStream, SCStreamConfiguration, SCWindow,
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{
    path::Path,
    sync::{Mutex, mpsc},
    time::Duration,
};

/// How long ScreenCaptureKit gets to answer a request.
const WAIT: Duration = Duration::from_secs(10);
/// `AVFileTypeQuickTimeMovie`.
const QUICKTIME: &str = "com.apple.quicktime-movie";
/// `AVVideoCodecTypeHEVC`.
const HEVC: &str = "hvc1";

/// The window's number for the window server, and its size in pixels.
fn window_of(window: &gpui::Window) -> Option<(u32, usize, usize)> {
    let RawWindowHandle::AppKit(handle) = HasWindowHandle::window_handle(window).ok()?.as_raw()
    else {
        return None;
    };
    // SAFETY: gpui's handle points at its window's view, which the window holds
    // while it is open.
    let view = unsafe { handle.ns_view.cast::<NSView>().as_ref() };
    let window = view.window()?;
    let frame = window.frame();
    let scale = window.backingScaleFactor();
    let pixels = |points: f64| (points * scale).round() as usize;
    Some((
        u32::try_from(window.windowNumber()).ok()?,
        pixels(frame.size.width),
        pixels(frame.size.height),
    ))
}

/// A window being recorded.
pub struct Recording {
    stream: Retained<SCStream>,
    _output: Retained<SCRecordingOutput>,
    _delegate: Retained<Finished>,
    finished: oneshot::Receiver<Result<(), String>>,
}

impl Recording {
    /// Starts recording `window`, as it is on screen, to a QuickTime movie at
    /// `path`.
    pub fn start(window: &gpui::Window, path: &Path) -> Result<Self> {
        let (window_id, width, height) =
            window_of(window).context("the window has no number on screen")?;
        let window = shareable_window(window_id)?;
        let path = path.to_str().context("the movie's path is not UTF-8")?;
        // SAFETY: each object is configured before the stream starts, and the
        // stream, its output and the output's delegate live as long as `Self`.
        unsafe {
            let filter = SCContentFilter::initWithDesktopIndependentWindow(
                SCContentFilter::alloc(),
                &window,
            );
            let config = SCStreamConfiguration::new();
            config.setWidth(width);
            config.setHeight(height);
            config.setShowsCursor(false);
            let stream = SCStream::initWithFilter_configuration_delegate(
                SCStream::alloc(),
                &filter,
                &config,
                None,
            );
            let movie = SCRecordingOutputConfiguration::new();
            movie.setOutputURL(&NSURL::fileURLWithPath(&NSString::from_str(path)));
            movie.setOutputFileType(&NSString::from_str(QUICKTIME));
            movie.setVideoCodecType(&NSString::from_str(HEVC));
            let (answer, finished) = oneshot::channel();
            let delegate = Finished::new(answer);
            let output = SCRecordingOutput::initWithConfiguration_delegate(
                SCRecordingOutput::alloc(),
                &movie,
                ProtocolObject::from_ref(&*delegate),
            );
            stream
                .addRecordingOutput_error(&output)
                .map_err(|error| anyhow!("{}", error.localizedDescription()))?;
            let (started, start) = mpsc::channel();
            let block = RcBlock::new(move |error: *mut NSError| {
                let _ = started.send(
                    error
                        .as_ref()
                        .map(|error| error.localizedDescription().to_string()),
                );
            });
            stream.startCaptureWithCompletionHandler(Some(&block));
            if let Some(error) = start
                .recv_timeout(WAIT)
                .context("the capture did not start")?
            {
                return Err(anyhow!("starting the capture: {error}"));
            }
            Ok(Self {
                stream,
                _output: output,
                _delegate: delegate,
                finished,
            })
        }
    }

    /// Stops recording, and resolves once the movie is written.
    pub async fn stop(self) -> Result<()> {
        // SAFETY: the stream was started by `start`.
        unsafe { self.stream.stopCaptureWithCompletionHandler(None) };
        self.finished
            .await
            .context("the recording ended without an answer")?
            .map_err(|error| anyhow!("writing the movie: {error}"))
    }
}

/// A ScreenCaptureKit window, passed from the thread its completion handler
/// runs on.
struct Shared(Retained<SCWindow>);

// SAFETY: an `SCWindow` is an immutable description of a window, read only
// after it arrives.
unsafe impl Send for Shared {}

/// The window numbered `window_id`, as ScreenCaptureKit lists it.
fn shareable_window(window_id: u32) -> Result<Retained<SCWindow>> {
    let (found, find) = mpsc::channel();
    let block = RcBlock::new(
        move |content: *mut SCShareableContent, error: *mut NSError| {
            // SAFETY: ScreenCaptureKit hands live content, or null with an error.
            let answer = match unsafe { (content.as_ref(), error.as_ref()) } {
                (Some(content), _) => unsafe { content.windows() }
                    .iter()
                    .find(|window| unsafe { window.windowID() } == window_id)
                    .map(Shared)
                    .ok_or_else(|| "the showcase's window is not on screen".to_owned()),
                (None, Some(error)) => Err(error.localizedDescription().to_string()),
                (None, None) => Err("ScreenCaptureKit listed nothing".to_owned()),
            };
            let _ = found.send(answer);
        },
    );
    // SAFETY: the block outlives the request, and answers once.
    unsafe { SCShareableContent::getShareableContentWithCompletionHandler(&block) };
    find.recv_timeout(WAIT)
        .context("ScreenCaptureKit did not answer; is Screen Recording allowed?")?
        .map(|window| window.0)
        .map_err(|error| anyhow!("listing windows: {error}"))
}

define_class!(
    /// Answers once the movie is written, or fails to be.
    #[unsafe(super(NSObject))]
    #[name = "BezelShowcaseRecordingFinished"]
    #[ivars = Mutex<Option<oneshot::Sender<Result<(), String>>>>]
    struct Finished;

    unsafe impl NSObjectProtocol for Finished {}

    unsafe impl SCRecordingOutputDelegate for Finished {
        #[unsafe(method(recordingOutputDidFinishRecording:))]
        fn did_finish(&self, _output: &SCRecordingOutput) {
            self.answer(Ok(()));
        }

        #[unsafe(method(recordingOutput:didFailWithError:))]
        fn did_fail(&self, _output: &SCRecordingOutput, error: &NSError) {
            self.answer(Err(error.localizedDescription().to_string()));
        }
    }
);

impl Finished {
    fn new(answer: oneshot::Sender<Result<(), String>>) -> Retained<Self> {
        let this = Self::alloc().set_ivars(Mutex::new(Some(answer)));
        // SAFETY: NSObject's initializer on a fresh instance.
        unsafe { msg_send![super(this), init] }
    }

    fn answer(&self, result: Result<(), String>) {
        if let Some(answer) = self
            .ivars()
            .lock()
            .ok()
            .and_then(|mut answer| answer.take())
        {
            let _ = answer.send(result);
        }
    }
}
