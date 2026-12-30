use crate::page::{Page, Present, platform::State};
use gpui::{self, AnyElement, App, Bounds, Hitbox, IntoElement as _, NativeView, Pixels, Window};
use raw_window_handle::{
    AppKitWindowHandle, HandleError, HasWindowHandle, RawWindowHandle, WindowHandle,
};
use std::{ptr::NonNull, rc::Rc};
use wry::WebViewExtMacOS as _;

impl Present for State {
    const COMPOSITED: bool = true;

    fn available(&self, _window: &Window) -> bool {
        true
    }

    fn element(&self, page: &Rc<Page>, window: &mut Window) -> Option<AnyElement> {
        let scaler = self.scaler.get().filter(|_| !self.is_offscreen())?;
        let handle = Window::window_handle(window);
        let mut native = self.native.borrow_mut();
        if native
            .as_ref()
            .is_none_or(|(shown_in, _)| *shown_in != handle)
        {
            // Dropping the last handle takes the scaler out of the old window.
            native.take();
            // SAFETY: the scaler is a live NSView in no hierarchy, and nothing
            // here sets its frame, its visibility or its superview.
            let view = unsafe {
                NativeView::with_focus(NonNull::from(&**scaler).cast(), page.focus.clone(), window)
            }
            .inspect_err(|error| tracing::warn!(%error, "webview: attach"))
            .ok()?;
            *native = Some((handle, view));
        }
        let (_, view) = native.as_ref()?;
        let accepts = crate::host::Surface::accepts_input(&**page);
        view.set_accepts_mouse(accepts);
        scaler.set_accepts_mouse(accepts);
        scaler.set_viewport(
            page.presentation
                .get()
                .map(|presentation| *presentation.viewport),
        );
        Some(view.clone().into_any_element())
    }

    fn paint(
        &self,
        page: &Rc<Page>,
        bounds: Bounds<Pixels>,
        _hitbox: &Hitbox,
        _owner: u64,
        window: &mut Window,
        cx: &mut App,
    ) {
        if bounds.intersect(&window.content_mask().bounds).is_empty() {
            page.park();
        } else {
            Page::place(page, bounds, window, cx);
        }
    }
}

impl HasWindowHandle for Page {
    fn window_handle(&self) -> Result<WindowHandle<'_>, HandleError> {
        let page = self.built().ok_or(HandleError::Unavailable)?.webview();
        let handle = RawWindowHandle::AppKit(AppKitWindowHandle::new(NonNull::from(&*page).cast()));
        // SAFETY: the Page retains the WKWebView for this borrowed handle's lifetime.
        Ok(unsafe { WindowHandle::borrow_raw(handle) })
    }
}
