use crate::page::platform::Responder;
use std::{cell::RefCell, fmt, rc::Rc};

/// A page's request for a URL on a scheme its [`crate::WebView`] was built
/// with ([`crate::WebView::with_scheme`]), arriving as
/// [`crate::WebViewEvent::Request`]. The first [`Self::respond`] answers it,
/// now or later; once it and every clone of it drop unanswered, it answers
/// 404.
#[derive(Clone)]
pub struct Request {
    /// The URL as the page asked for it, `scheme://host/path`.
    pub url: String,
    pending: Rc<Pending>,
}

/// What a [`Request`] is answered with.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Response {
    pub status: u16,
    /// The `Content-Type` header. A script loaded as a module, or a style,
    /// is refused without the matching type.
    pub content_type: Option<String>,
    pub body: Vec<u8>,
}

struct Pending(RefCell<Option<Responder>>);

impl Request {
    pub(crate) fn new(url: String, responder: Responder) -> Self {
        Self {
            url,
            pending: Rc::new(Pending(RefCell::new(Some(responder)))),
        }
    }

    pub fn respond(&self, response: Response) {
        if let Some(responder) = self.pending.0.borrow_mut().take() {
            responder.respond(response);
        }
    }
}

impl PartialEq for Request {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.pending, &other.pending)
    }
}

impl Eq for Request {}

impl fmt::Debug for Request {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Request").field("url", &self.url).finish()
    }
}

impl Response {
    /// A response of `status` with no body.
    pub fn status(status: u16) -> Self {
        Self {
            status,
            ..Self::default()
        }
    }
}

impl Drop for Pending {
    fn drop(&mut self) {
        if let Some(responder) = self.0.get_mut().take() {
            responder.respond(Response::status(404));
        }
    }
}
