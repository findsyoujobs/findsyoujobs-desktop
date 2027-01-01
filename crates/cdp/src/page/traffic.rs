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

/// 1 request that a page sends data with.
struct Post {
    id: RequestId,
    /// The document that waits for the answer. A form that Chrome itself sends has none.
    loader: Option<LoaderId>,
    request: Request,
    is_own_site: bool,
    /// Whether its answer is a good one, once it has one.
    is_good: Option<bool>,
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
    last: Option<Instant>,
}

impl Traffic {
    pub fn stir(&mut self) {
        self.last = Some(Instant::now());
    }

    pub fn last(&self) -> Option<Instant> {
        self.last
    }

    /// Hears of a request. One that repeats a request with a good answer is a poll, and counts no more.
    pub fn begin(&mut self, sent: RequestWillBeSent) {
        let RequestWillBeSent {
            request_id: id,
            loader_id,
            document_url,
            request,
            kind,
        } = sent;
        let has_data = !matches!(request.method.as_str(), "GET" | "HEAD" | "OPTIONS");
        let post = Post {
            loader: (kind != ResourceType::Document).then_some(loader_id),
            is_own_site: site(&request.url) == site(&document_url),
            is_good: None,
            request,
            id,
        };
        let is_known = |known: &Post| {
            let is_poll = known.is_good == Some(true) && known.request == post.request;
            known.id == post.id || is_poll && !post.holds_file()
        };
        if kind != ResourceType::Other && has_data && !self.posts.iter().any(is_known) {
            self.posts.push(post);
            self.stir();
        }
    }

    pub fn answer(&mut self, id: &RequestId, is_good: bool) {
        let mut waiting = self.posts.iter_mut().filter(|post| post.is_good.is_none());
        if let Some(post) = waiting.find(|post| post.id == *id) {
            post.is_good = Some(is_good);
            self.stir();
        }
    }

    fn running<'a>(&'a self, documents: &'a [Document]) -> impl Iterator<Item = &'a Post> {
        self.posts.iter().filter(|post| {
            let is_here =
                |loader: &LoaderId| documents.iter().any(|document| document.loader == *loader);
            post.is_good.is_none() && post.loader.as_ref().is_none_or(is_here)
        })
    }

    /// What the page sent, or `None` while a request still runs.
    pub fn sent(&self, documents: &[Document]) -> Option<Sent> {
        let is_over = self.running(documents).next().is_none();
        is_over.then(|| Sent {
            requests: self.posts.len(),
            has_failed: self
                .posts
                .last()
                .is_some_and(|post| post.is_good == Some(false)),
            last: self.last,
        })
    }

    pub fn requests(&self) -> usize {
        self.posts.len()
    }

    /// Whether a request still runs that holds a file, or that goes to the page's own site.
    pub fn uploads(&self, documents: &[Document]) -> bool {
        let mut running = self.running(documents);
        running.any(|post| post.holds_file() || post.is_own_site)
    }
}

/// The scheme, the host and the port of a URL.
fn site(url: &str) -> &str {
    let host = url.find("://").map_or(0, |at| at + 3);
    let end = url[host..].find(['/', '?', '#']);
    end.map_or(url, |end| &url[..host + end])
}
