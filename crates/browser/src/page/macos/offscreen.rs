use gpui::{Pixels, Size};
use objc2::{MainThreadMarker, MainThreadOnly, rc::Retained};
use objc2_app_kit::{
    NSBackingStoreType, NSView, NSWindow, NSWindowCollectionBehavior, NSWindowStyleMask,
};
use objc2_foundation::{NSPoint, NSRect, NSSize};

/// Left of and below every display.
const AWAY: f64 = -20_000.;

/// A window no display shows, for a page drawn only to be pictured. macOS can
/// move it onto a display, as when a full screen window changes displays, so it
/// is transparent too, which snapshots of the page are not. WebKit
/// lays a page out and shows its videos' frames only in a window that is
/// ordered in, and gpui places a page only in a window the system presents.
pub(super) struct Offscreen(Retained<NSWindow>);

impl Offscreen {
    pub(super) fn new(page: &NSView) -> Option<Self> {
        let mtm = MainThreadMarker::new()?;
        let frame = NSRect::new(NSPoint::new(AWAY, AWAY), NSSize::new(1., 1.));
        // SAFETY: NSWindow's designated initializer, on the main thread. The
        // window is held here, so closing it must not release it as well.
        let window = unsafe {
            let window = NSWindow::initWithContentRect_styleMask_backing_defer(
                NSWindow::alloc(mtm),
                frame,
                NSWindowStyleMask::Borderless,
                NSBackingStoreType::Buffered,
                false,
            );
            window.setReleasedWhenClosed(false);
            window
        };
        window.setCollectionBehavior(
            NSWindowCollectionBehavior::Transient
                | NSWindowCollectionBehavior::IgnoresCycle
                | NSWindowCollectionBehavior::CanJoinAllSpaces,
        );
        window.setExcludedFromWindowsMenu(true);
        window.setIgnoresMouseEvents(true);
        window.setAlphaValue(0.);
        window.setContentView(Some(page));
        window.orderBack(None);
        Some(Self(window))
    }

    pub(super) fn resize(&self, size: Size<Pixels>) {
        self.0.setContentSize(NSSize::new(
            f64::from(f32::from(size.width)),
            f64::from(f32::from(size.height)),
        ));
    }
}

impl Drop for Offscreen {
    fn drop(&mut self) {
        self.0.setContentView(None);
        self.0.close();
    }
}
