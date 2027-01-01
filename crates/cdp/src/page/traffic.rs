use std::time::Instant;

use super::state::Document;
use crate::commands::network::{Request, RequestId, RequestWillBeSent, ResourceType};
use crate::commands::page::LoaderId;

/// What a page sent, once it has the answer to all of it.
#[derive(Clone, Copy, Debug)]
pub struct Sent {
    /// How many requests it was.
    pub requests: usize,
    /// Whether the last one failed, so that the page may try it again.
    pub has_failed: bool,
    /// When the last answer came, or the app acted on the page after it. `None` says that the app never
    /// listened.
    pub last: Option<Instant>,
}

struct Post {
    id: RequestId,
    /// The document that waits for the answer. A form that Chrome itself sends has none.
    loader: Option<LoaderId>,
    request: Request,
    is_own_site: bool,
    /// The status of its answer, or 0 once it failed.
    status: Option<u16>,
}

impl Post {
    fn holds_file(&self) -> bool {
        self.request.has_post_data && self.request.post_data.is_none()
    }
}

/// The requests with data that a page sent since the app listened.
#[derive(Default)]
pub(super) struct Traffic {
    posts: Vec<Post>,
    /// When the last of them began or got its answer, or the app acted on the page.
    pub last: Option<Instant>,
    /// When the page last sent data, by a beacon to its own site too, in milliseconds since 1970, UTC.
    pub sent_at: f64,
}

impl Traffic {
    pub fn stir(&mut self) {
        self.last = Some(Instant::now());
    }

    /// Hears of a request. One that repeats a request with a good answer is a poll, and counts no more.
    pub fn begin(&mut self, sent: RequestWillBeSent) {
        let (kind, method) = (sent.kind, sent.request.method.as_str());
        let has_data = !matches!(method, "GET" | "HEAD" | "OPTIONS");
        let post = Post {
            id: sent.request_id,
            loader: (kind != ResourceType::Document).then_some(sent.loader_id),
            is_own_site: origin(&sent.request.url) == origin(&sent.document_url),
            request: sent.request,
            status: None,
        };
        let is_known = |known: &Post| {
            let is_poll = matches!(known.status, Some(1..400)) && known.request == post.request;
            known.id == post.id || is_poll && !post.holds_file()
        };
        if kind == ResourceType::Other || !has_data || self.posts.iter().any(is_known) {
            return;
        }
        let is_beacon = kind == ResourceType::Ping;
        if !is_beacon || post.is_own_site {
            self.sent_at = sent.wall_time * 1000.0;
        }
        if !is_beacon {
            self.posts.push(post);
            self.stir();
        }
    }

    /// Hears that a request ended. One that failed has the status 0.
    pub fn answer(&mut self, id: &RequestId, status: u16) {
        let mut waiting = self.posts.iter_mut().filter(|post| post.status.is_none());
        if let Some(post) = waiting.find(|post| post.id == *id) {
            post.status = Some(status);
            self.stir();
        }
    }

    fn running<'a>(&'a self, documents: &'a [Document]) -> impl Iterator<Item = &'a Post> {
        self.posts.iter().filter(|post| {
            let is_here =
                |loader: &LoaderId| documents.iter().any(|document| document.loader == *loader);
            post.status.is_none() && post.loader.as_ref().is_none_or(is_here)
        })
    }

    /// What the page sent, or `None` while a request still runs.
    pub fn sent(&self, documents: &[Document]) -> Option<Sent> {
        let is_over = self.running(documents).next().is_none();
        let last_one = self.posts.last();
        is_over.then(|| Sent {
            requests: self.posts.len(),
            has_failed: last_one.is_some_and(|post| matches!(post.status, Some(0 | 400..))),
            last: self.last,
        })
    }

    pub fn requests(&self) -> usize {
        self.posts.len()
    }

    /// A server that answers with 500 may have the form, and so may one whose answer got lost.
    pub fn was_refused(&self) -> bool {
        let mut all = self.posts.iter();
        !self.posts.is_empty() && all.all(|post| matches!(post.status, Some(400..500)))
    }

    /// Whether a request still runs that holds a file, or that goes to the page's own site.
    pub fn uploads(&self, documents: &[Document]) -> bool {
        let mut running = self.running(documents);
        running.any(|post| post.holds_file() || post.is_own_site)
    }
}

fn origin(url: &str) -> &str {
    let host = url.find("://").map_or(0, |at| at + 3);
    let end = url[host..].find(['/', '?', '#']);
    end.map_or(url, |end| &url[..host + end])
}
