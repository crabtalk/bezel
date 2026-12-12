use crate::page::Report;
use block2::RcBlock;
use objc2::{MainThreadOnly as _, Message as _, rc::Retained, runtime::AnyObject};
use objc2_app_kit::{NSEvent, NSEventMask, NSView};
use std::ptr::{self, NonNull};

/// Reports [`Report::Magnified`] for a pinch over the page.
pub(super) struct Monitor(Retained<AnyObject>);

impl Monitor {
    pub(super) fn new(page: &NSView, reports: async_channel::Sender<Report>) -> Option<Self> {
        let page = page.retain();
        let block = RcBlock::new(move |event: NonNull<NSEvent>| -> *mut NSEvent {
            // SAFETY: AppKit supplies a live event on the main thread.
            if over(unsafe { event.as_ref() }, &page) {
                let _ = reports.try_send(Report::Magnified);
            }
            event.as_ptr()
        });
        let mask = NSEventMask::Magnify | NSEventMask::SmartMagnify;
        // SAFETY: the block returns the event unchanged.
        let monitor =
            unsafe { NSEvent::addLocalMonitorForEventsMatchingMask_handler(mask, &block) }?;
        Some(Self(monitor))
    }
}

impl Drop for Monitor {
    fn drop(&mut self) {
        // SAFETY: this token came from addLocalMonitor and is removed once.
        unsafe { NSEvent::removeMonitor(&self.0) };
    }
}

/// Whether AppKit sends `event` to the page or a view inside it.
fn over(event: &NSEvent, page: &NSView) -> bool {
    let Some(window) = page.window() else {
        return false;
    };
    if !event
        .window(page.mtm())
        .is_some_and(|event_window| ptr::eq(&*window, &*event_window))
    {
        return false;
    }
    let Some(content) = window.contentView() else {
        return false;
    };
    // SAFETY: AppKit delivers these events on the main thread.
    let parent = unsafe { content.superview() };
    let position = parent.map_or(event.locationInWindow(), |parent| {
        parent.convertPoint_fromView(event.locationInWindow(), None)
    });
    content
        .hitTest(position)
        .is_some_and(|hit| hit.isDescendantOf(page))
}
