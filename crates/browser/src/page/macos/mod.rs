use crate::{
    Response,
    page::{Edit, Report},
};
use gpui::{AnyWindowHandle, App, NativeView, RenderImage, Window};
use objc2::rc::Retained;
use std::{
    cell::{Cell, OnceCell, RefCell},
    sync::Arc,
};
use wry::WebViewExtMacOS;

mod magnify;
mod offscreen;
mod presentation;
mod scaler;

pub(super) const BINDS_EDITS: bool = true;

/// Answers one of the page's requests on its host's schemes.
pub(crate) struct Responder(pub(crate) wry::RequestAsyncResponder);

pub(crate) struct State {
    magnify: OnceCell<Option<magnify::Monitor>>,
    scaler: OnceCell<Retained<scaler::Scaler>>,
    /// The page's view in the window that shows it.
    native: RefCell<Option<(AnyWindowHandle, NativeView)>>,
    /// The window that holds the page while it is off screen.
    offscreen: RefCell<Option<offscreen::Offscreen>>,
}

impl Responder {
    pub(crate) fn respond(self, response: Response) {
        let mut built = wry::http::Response::builder().status(response.status);
        if let Some(content_type) = response.content_type {
            built = built.header(wry::http::header::CONTENT_TYPE, content_type);
        }
        let answer = built.body(response.body).unwrap_or_else(|error| {
            tracing::warn!(%error, "webview: scheme response");
            let mut failed = wry::http::Response::new(Vec::new());
            *failed.status_mut() = wry::http::StatusCode::INTERNAL_SERVER_ERROR;
            failed
        });
        self.0.respond(answer);
    }
}

impl State {
    pub(super) fn new(_cx: &App, _reports: async_channel::Sender<Report>) -> Self {
        Self {
            magnify: OnceCell::new(),
            scaler: OnceCell::new(),
            native: RefCell::new(None),
            offscreen: RefCell::new(None),
        }
    }

    /// Takes the page out of the window `build` put it in, into the scaler
    /// gpui shows.
    pub(super) fn attach(&self, view: &wry::WebView, reports: &async_channel::Sender<Report>) {
        let page = view.webview();
        page.setAutoresizingMask(objc2_app_kit::NSAutoresizingMaskOptions::ViewNotSizable);
        page.removeFromSuperview();
        page.setHidden(false);
        let mtm = objc2::MainThreadMarker::new().expect("the page is built on the main thread");
        let _ = self.scaler.set(scaler::Scaler::new(&page, mtm));
        let _ = self
            .magnify
            .set(magnify::Monitor::new(&page, reports.clone()));
    }

    /// Lays the page out at `viewport` in a window off screen, or with `None`
    /// takes it out of that window.
    pub(super) fn set_offscreen(&self, viewport: Option<gpui::Size<gpui::Pixels>>) {
        let Some(scaler) = self.scaler.get() else {
            return;
        };
        let mut offscreen = self.offscreen.borrow_mut();
        let Some(viewport) = viewport else {
            offscreen.take();
            return;
        };
        if offscreen.is_none() {
            // Dropping the handle takes the scaler out of the host's window.
            self.native.borrow_mut().take();
            *offscreen = offscreen::Offscreen::new(scaler);
        }
        scaler.set_viewport(Some(viewport));
        if let Some(offscreen) = offscreen.as_ref() {
            offscreen.resize(viewport);
        }
    }

    pub(super) fn is_offscreen(&self) -> bool {
        self.offscreen.borrow().is_some()
    }

    pub(super) fn watch_keys(&self, _window: &Window) {}

    pub(super) fn holds_keys(&self, view: &wry::WebView) -> bool {
        holds(&view.webview())
    }
}

pub(super) fn start(_window: &Window, _cx: &mut App) {}

/// Uses the persistent store `identifier` names; wry falls back to the default
/// store before macOS 14.
pub(super) fn store<'a>(
    builder: wry::WebViewBuilder<'a>,
    identifier: Option<[u8; 16]>,
) -> wry::WebViewBuilder<'a> {
    use wry::WebViewBuilderExtDarwin;

    match identifier {
        Some(identifier) => builder.with_data_store_identifier(identifier),
        None => builder,
    }
}

/// Whether the page, or a view inside it, is its window's first responder.
fn holds(page: &objc2_app_kit::NSView) -> bool {
    use objc2_app_kit::NSView;

    let Some(window) = page.window() else {
        return false;
    };
    window
        .firstResponder()
        .and_then(|responder| responder.downcast::<NSView>().ok())
        .is_some_and(|responder| responder.isDescendantOf(page))
}

/// Sent down the key window's responder chain, where the page's view is
/// first while it holds keys.
pub(super) fn edit(edit: Edit) {
    use objc2::{MainThreadMarker, sel};
    use objc2_app_kit::NSApplication;

    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let action = match edit {
        Edit::Copy => sel!(copy:),
        Edit::Cut => sel!(cut:),
        Edit::Paste => sel!(paste:),
        Edit::SelectAll => sel!(selectAll:),
        Edit::Undo => sel!(undo:),
        Edit::Redo => sel!(redo:),
    };
    // SAFETY: a nil target resolves along the responder chain, and every
    // action here takes a sender, which may be nil.
    unsafe { NSApplication::sharedApplication(mtm).sendAction_to_from(action, None, None) };
}

pub(super) fn back(view: &wry::WebView) {
    // SAFETY: called on the main thread.
    unsafe { view.webview().goBack() };
}

pub(super) fn forward(view: &wry::WebView) {
    // SAFETY: called on the main thread.
    unsafe { view.webview().goForward() };
}

pub(super) fn allow_magnification(view: &wry::WebView, allowed: bool) {
    // SAFETY: called on the main thread.
    unsafe { view.webview().setAllowsMagnification(allowed) };
}

pub(super) fn magnification(view: &wry::WebView) -> f64 {
    // SAFETY: called on the main thread.
    unsafe { view.webview().magnification() }
}

/// About the middle of the page's bounds.
pub(super) fn magnify(view: &wry::WebView, level: f64) {
    let page = view.webview();
    let bounds = page.bounds();
    let middle =
        objc2_core_foundation::CGPoint::new(bounds.size.width / 2., bounds.size.height / 2.);
    // SAFETY: called on the main thread.
    unsafe { page.setMagnification_centeredAtPoint(level, middle) };
}

pub(super) fn reload_bypassing_cache(view: &wry::WebView) {
    // SAFETY: called on the main thread.
    unsafe { view.webview().reloadFromOrigin() };
}

/// Opens the inspector in its own window. Attached, WebKit adds the inspector
/// to the page's superview, the scaler, and resizes the page behind gpui's
/// layout.
#[cfg(feature = "inspector")]
pub(super) fn open_inspector(view: &wry::WebView) {
    use objc2::{rc::Retained, runtime::AnyObject};

    view.open_devtools();
    // SAFETY: `_inspector` is WKWebView's private `_WKInspector`, present on
    // a page built with developer extras, which `open_devtools` assumes too.
    unsafe {
        let inspector: Option<Retained<AnyObject>> = objc2::msg_send![&*view.webview(), _inspector];
        if let Some(inspector) = inspector {
            let _: () = objc2::msg_send![&inspector, detach];
        }
    }
}

/// Makes a one-page PDF of the page's `width` by `height` rect from its top
/// left, in the view's points, which are CSS pixels; WebKit lays out what
/// lies past the visible rect for it. `done` runs on the main thread.
pub(super) fn pdf(view: &wry::WebView, width: f64, height: f64, done: crate::page::PdfDone) {
    use block2::RcBlock;
    use objc2_core_foundation::{CGPoint, CGRect, CGSize};
    use objc2_foundation::{NSData, NSError};
    use objc2_web_kit::WKPDFConfiguration;

    let Some(mtm) = objc2::MainThreadMarker::new() else {
        done(Err("a page PDF is made on the main thread".into()));
        return;
    };
    let done = Cell::new(Some(done));
    let block = RcBlock::new(move |data: *mut NSData, error: *mut NSError| {
        // SAFETY: WebKit hands valid data, or null with an error.
        let pdf = match unsafe { (data.as_ref(), error.as_ref()) } {
            (Some(data), _) => Ok(data.to_vec()),
            (None, Some(error)) => Err(error.localizedDescription().to_string()),
            (None, None) => Err("WebKit made no PDF".into()),
        };
        if let Some(done) = done.take() {
            done(pdf);
        }
    });
    // SAFETY: called on the main thread, with a configuration it owns.
    unsafe {
        let configuration = WKPDFConfiguration::new(mtm);
        configuration.setRect(CGRect::new(CGPoint::ZERO, CGSize::new(width, height)));
        view.webview()
            .createPDFWithConfiguration_completionHandler(Some(&configuration), &block);
    }
}

/// Takes a still of the page's visible rect, `width` device pixels wide or at
/// the backing scale. `done` runs on the main thread.
pub(super) fn capture(
    view: &wry::WebView,
    width: Option<u32>,
    done: impl FnOnce(Option<Arc<RenderImage>>) + 'static,
) -> bool {
    use block2::RcBlock;
    use objc2::MainThreadMarker;
    use objc2_app_kit::NSImage;
    use objc2_foundation::{NSError, NSNumber};
    use objc2_web_kit::WKSnapshotConfiguration;

    let done = Cell::new(Some(done));
    let block = RcBlock::new(move |picture: *mut NSImage, _: *mut NSError| {
        // SAFETY: WebKit hands a valid image, or null with an error.
        let still = unsafe { picture.as_ref() }.and_then(pixels);
        if let Some(done) = done.take() {
            done(still);
        }
    });
    let page = view.webview();
    let configuration = width.and_then(|width| {
        // WebKit takes the width in points, of the window the page is in.
        let scale = page.window()?.backingScaleFactor();
        // SAFETY: called on the main thread, as the marker checks.
        let configuration = unsafe { WKSnapshotConfiguration::new(MainThreadMarker::new()?) };
        let points = NSNumber::new_f64(f64::from(width) / scale);
        unsafe { configuration.setSnapshotWidth(Some(&points)) };
        Some(configuration)
    });
    // SAFETY: called on the main thread. No rect in the configuration, or no
    // configuration, takes the visible one.
    unsafe {
        page.takeSnapshotWithConfiguration_completionHandler(configuration.as_deref(), &block);
    }
    true
}

/// An `NSImage` is drawn into a bitmap to become pixels at all.
fn pixels(picture: &objc2_app_kit::NSImage) -> Option<Arc<RenderImage>> {
    use objc2_core_foundation::{CGPoint, CGRect, CGSize};
    use objc2_core_graphics::{
        CGBitmapContextCreate, CGColorSpace, CGContext, CGImage, CGImageAlphaInfo,
        CGImageByteOrderInfo, kCGColorSpaceSRGB,
    };

    // SAFETY: a null rect and no context ask for the best representation.
    let picture =
        unsafe { picture.CGImageForProposedRect_context_hints(std::ptr::null_mut(), None, None) }?;
    let (width, height) = (
        CGImage::width(Some(&picture)),
        CGImage::height(Some(&picture)),
    );
    if width == 0 || height == 0 {
        return None;
    }
    let mut bytes = vec![0u8; width * height * 4];
    // SAFETY: reads an immutable CoreGraphics constant.
    let space = CGColorSpace::with_name(Some(unsafe { kCGColorSpaceSRGB }))?;
    // BGRA in memory, which is what `RenderImage` holds.
    let info = CGImageAlphaInfo::PremultipliedFirst.0 | CGImageByteOrderInfo::Order32Little.0;
    // SAFETY: `bytes` holds `height` rows of `width * 4` bytes and outlives
    // the context.
    let context = unsafe {
        CGBitmapContextCreate(
            bytes.as_mut_ptr().cast(),
            width,
            height,
            8,
            width * 4,
            Some(&space),
            info,
        )
    }?;
    let rect = CGRect::new(CGPoint::ZERO, CGSize::new(width as f64, height as f64));
    CGContext::draw_image(Some(&context), rect, Some(&picture));
    drop(context);
    let buffer =
        image::RgbaImage::from_raw(width.try_into().ok()?, height.try_into().ok()?, bytes)?;
    Some(Arc::new(RenderImage::new([image::Frame::new(buffer)])))
}

/// A WKWebView reports `AppleWebKit/605.1.15 (KHTML, like Gecko)` and no
/// browser, and some sites (Google) serve an unknown browser a basic page.
pub(super) fn default_user_agent() -> Option<String> {
    use objc2_foundation::{NSBundle, NSString};

    let version = NSBundle::bundleWithPath(&NSString::from_str("/Applications/Safari.app"))
        .and_then(|safari| {
            safari.objectForInfoDictionaryKey(&NSString::from_str("CFBundleShortVersionString"))
        })
        .and_then(|version| version.downcast::<NSString>().ok())
        .map_or_else(|| "26.0".to_owned(), |version| version.to_string());
    Some(format!(
        "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 \
         (KHTML, like Gecko) Version/{version} Safari/605.1.15"
    ))
}

/// The store `store` names: the store for its identifier from macOS 14, the
/// default store otherwise. `None` off the main thread.
fn website_store(
    store: &crate::DataStore,
) -> Option<(
    objc2::rc::Retained<objc2_web_kit::WKWebsiteDataStore>,
    objc2::MainThreadMarker,
)> {
    use objc2_foundation::NSUUID;
    use objc2_web_kit::WKWebsiteDataStore;

    let mtm = objc2::MainThreadMarker::new()?;
    // SAFETY: on the main thread, as the marker proves.
    let data = unsafe {
        match store.identifier {
            Some(identifier) if objc2::available!(macos = 14.0) => {
                WKWebsiteDataStore::dataStoreForIdentifier(&NSUUID::from_bytes(identifier), mtm)
            }
            _ => WKWebsiteDataStore::defaultDataStore(mtm),
        }
    };
    Some((data, mtm))
}

/// Removes every kind of data from the store `store` names.
pub(super) fn clear_store(store: &crate::DataStore, done: impl FnOnce(bool) + Send + 'static) {
    use objc2_foundation::NSDate;
    use objc2_web_kit::WKWebsiteDataStore;

    let Some((data, mtm)) = website_store(store) else {
        done(false);
        return;
    };
    let done = std::cell::Cell::new(Some(done));
    // SAFETY: on the main thread, as `website_store` proves.
    unsafe {
        let types = WKWebsiteDataStore::allWebsiteDataTypes(mtm);
        let since = NSDate::dateWithTimeIntervalSince1970(0.0);
        let handler = block2::RcBlock::new(move || {
            if let Some(done) = done.take() {
                done(true);
            }
        });
        data.removeDataOfTypes_modifiedSince_completionHandler(&types, &since, &handler);
    }
}

/// The sites holding any kind of data in the store `store` names, by the
/// name WebKit shows for each.
pub(super) fn store_usage(
    store: &crate::DataStore,
    done: impl FnOnce(Option<crate::Usage>) + Send + 'static,
) {
    use objc2_foundation::NSArray;
    use objc2_web_kit::{WKWebsiteDataRecord, WKWebsiteDataStore};

    let Some((data, mtm)) = website_store(store) else {
        done(None);
        return;
    };
    let done = std::cell::Cell::new(Some(done));
    // SAFETY: on the main thread, as `website_store` proves; WebKit hands the
    // records to the handler on the main thread.
    unsafe {
        let types = WKWebsiteDataStore::allWebsiteDataTypes(mtm);
        let handler = block2::RcBlock::new(
            move |records: std::ptr::NonNull<NSArray<WKWebsiteDataRecord>>| {
                let sites = records
                    .as_ref()
                    .iter()
                    .map(|record| record.displayName().to_string())
                    .collect();
                if let Some(done) = done.take() {
                    done(Some(crate::Usage { sites }));
                }
            },
        );
        data.fetchDataRecordsOfTypes_completionHandler(&types, &handler);
    }
}

pub(super) fn navigate(
    view: &wry::WebView,
    url: &str,
    read_access: Option<&std::path::Path>,
) -> anyhow::Result<()> {
    if let Some(directory) = read_access.filter(|_| url.starts_with("file:")) {
        use objc2_foundation::{NSString, NSURL};
        let url = NSURL::URLWithString(&NSString::from_str(url))
            .ok_or_else(|| anyhow::anyhow!("invalid file URL"))?;
        let root = NSURL::fileURLWithPath_isDirectory(
            &NSString::from_str(&directory.to_string_lossy()),
            true,
        );
        unsafe {
            view.webview()
                .loadFileURL_allowingReadAccessToURL(&url, &root);
        }
    } else {
        view.load_url(url)?;
    }
    Ok(())
}
