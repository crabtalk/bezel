use gpui::{Pixels, Size};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, rc::Retained};
use objc2_app_kit::NSView;
use objc2_foundation::{NSPoint, NSRect, NSSet, NSSize};
use std::cell::Cell;

/// What the page is laid out at, and whether it takes the mouse.
pub(super) struct Shown {
    viewport: Cell<Option<NSSize>>,
    accepts_mouse: Cell<bool>,
}

define_class!(
    /// Holds the page, laid out at the viewport while one is set and drawn
    /// scaled to the frame gpui gives this view; at its frame otherwise.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "BezelWebViewScaler"]
    #[ivars = Shown]
    pub(super) struct Scaler;

    impl Scaler {
        #[unsafe(method(setFrameSize:))]
        fn set_frame_size(&self, size: NSSize) {
            // SAFETY: NSView's own implementation, with its own argument.
            let () = unsafe { msg_send![super(self), setFrameSize: size] };
            self.lay_out();
        }

        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        /// AppKit's own search for the view a drag is over, which asks neither
        /// `hitTest:` nor which types a WKWebView is registered for.
        #[unsafe(method(_hitTest:dragTypes:))]
        fn hit_test_drag(&self, point: *mut NSPoint, types: *mut NSSet) -> *mut NSView {
            if !self.ivars().accepts_mouse.get() {
                return std::ptr::null_mut();
            }
            // SAFETY: NSView's own implementation, with its own arguments.
            unsafe { msg_send![super(self), _hitTest: point, dragTypes: types] }
        }
    }
);

impl Scaler {
    pub(super) fn new(page: &NSView, mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(Shown {
            viewport: Cell::new(None),
            accepts_mouse: Cell::new(true),
        });
        // SAFETY: NSView's designated initializer on a fresh instance.
        let this: Retained<Self> = unsafe { msg_send![super(this), initWithFrame: NSRect::ZERO] };
        this.addSubview(page);
        this.lay_out();
        this
    }

    /// Without the mouse, files dragged over the page go to what is behind it.
    pub(super) fn set_accepts_mouse(&self, accepts: bool) {
        self.ivars().accepts_mouse.set(accepts);
    }

    pub(super) fn set_viewport(&self, viewport: Option<Size<Pixels>>) {
        let viewport = viewport.map(|size| {
            NSSize::new(
                f64::from(f32::from(size.width)),
                f64::from(f32::from(size.height)),
            )
        });
        if self.ivars().viewport.replace(viewport) != viewport {
            self.lay_out();
        }
    }

    /// A bounds size apart from the frame's scales what the view draws, and
    /// where its events land, by their ratio.
    fn lay_out(&self) {
        let frame = self.frame().size;
        let size = match self.ivars().viewport.get() {
            Some(viewport) if frame.width > 0. && frame.height > 0. => viewport,
            _ => frame,
        };
        self.setBoundsSize(size);
        for page in self.subviews() {
            page.setFrame(NSRect::new(NSPoint::ZERO, size));
        }
    }
}
