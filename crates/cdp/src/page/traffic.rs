use std::collections::HashSet;
use std::time::{Duration, Instant};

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

/// What a page got for all its requests with data.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answered {
    /// It sent none, and opened no tab that could.
    NoRequest,
    /// The server refused each of them, with a status of 400 to 499 that does not ask the page to try again.
    Refused,
    /// Each of them got its whole answer, and no status was 500 or above.
    Whole,
    /// A server that answers with 500 may have taken what it got, and so may one whose answer broke off or did
    /// not come yet. The app does not hear what a tab sends that the page opened. And a page may send by itself again
    /// what the server asked it to send later.
    Unclear,
}

struct Post {
    id: RequestId,
    /// The document that waits for the answer. A form that Chrome itself sends has none, and so has a request of a
    /// worker.
    loader: Option<LoaderId>,
    request: Request,
    is_own_site: bool,
    /// Whether the server took it and sent the page on to another address.
    is_sent_on: bool,
    /// The status of its answer, or 0 once it failed.
    status: Option<u16>,
    /// Whether the page has the whole answer.
    is_whole: bool,
}

impl Post {
    fn holds_file(&self) -> bool {
        self.request.has_post_data && self.request.post_data.is_none()
    }

    fn is_taken(&self) -> bool {
        matches!(self.status, Some(1..400))
    }

    /// The status of a page that the server sent it on to says nothing of it.
    fn is_refused(&self) -> bool {
        let asks_again = matches!(self.status, Some(408 | 425 | 429));
        !self.is_sent_on && !asks_again && matches!(self.status, Some(400..500))
    }
}

/// The requests with data that a page sent since the app listened.
#[derive(Default)]
pub(super) struct Traffic {
    posts: Vec<Post>,
    /// Whether a file before the last one did not arrive.
    has_lost_earlier: bool,
    /// When the page got its last file.
    got_file: Option<Instant>,
    /// How long after that the page had the last answer to a request with a file.
    pub upload_took: Option<Duration>,
    /// Whether only the app fills the form now, so that each address it hears of is no address of a submit.
    pub learns: bool,
    known: HashSet<String>,
    /// How many requests went to an address that the page sent nothing to while it learned.
    pub news: usize,
    /// How many tabs the page opened since the app listened.
    pub tabs: usize,
    /// When the last of them began or got its answer, or the app acted on the page.
    pub last: Option<Instant>,
}

impl Traffic {
    /// Forgets the requests before now, and keeps which addresses they went to.
    pub fn listen(&mut self) {
        self.posts.clear();
        self.tabs = 0;
        (self.learns, self.has_lost_earlier) = (false, false);
        self.stir();
    }

    /// The page gets another file.
    pub fn take_file(&mut self) {
        self.has_lost_earlier = self.has_lost_file();
        (self.got_file, self.upload_took) = (Some(Instant::now()), None);
        self.stir();
    }

    pub fn stir(&mut self) {
        self.last = Some(Instant::now());
    }

    /// Hears of a request. One that repeats a request with a good answer is a poll, and counts no more.
    pub fn begin(&mut self, sent: RequestWillBeSent, is_of_worker: bool) {
        let (kind, method) = (sent.kind, sent.request.method.as_str());
        let has_data = !matches!(method, "GET" | "HEAD" | "OPTIONS");
        let mut posts = self.posts.iter_mut();
        if !has_data && let Some(post) = posts.find(|post| post.id == sent.request_id) {
            post.is_sent_on = true;
        }
        let post = Post {
            id: sent.request_id,
            loader: (kind != ResourceType::Document && !is_of_worker).then_some(sent.loader_id),
            is_own_site: origin(&sent.request.url) == origin(&sent.document_url),
            request: sent.request,
            is_sent_on: false,
            status: None,
            is_whole: false,
        };
        let is_known = |known: &Post| {
            let is_poll = known.is_taken() && known.request == post.request;
            known.id == post.id || is_poll && !post.holds_file()
        };
        if kind == ResourceType::Other || !has_data || self.posts.iter().any(is_known) {
            return;
        }
        if self.learns {
            self.known.insert(post.request.url.clone());
        } else if !self.known.contains(&post.request.url) {
            self.news += 1;
        }
        if self.last.is_some() {
            self.posts.push(post);
            self.stir();
        }
    }

    /// Hears that a request ended. One that failed has the status 0.
    pub fn answer(&mut self, id: &RequestId, status: u16) {
        let mut waiting = self.posts.iter_mut().filter(|post| post.status.is_none());
        if let Some(post) = waiting.find(|post| post.id == *id) {
            post.status = Some(status);
            if post.holds_file() {
                self.upload_took = self.got_file.map(|at| at.elapsed());
            }
            self.stir();
        }
    }

    pub fn finish(&mut self, id: &RequestId) {
        if let Some(post) = self.posts.iter_mut().find(|post| post.id == *id) {
            post.is_whole = true;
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

    /// The status of each answer, or 0 for a request that failed.
    pub fn statuses(&self) -> Vec<Option<u16>> {
        self.posts.iter().map(|post| post.status).collect()
    }

    pub fn answers(&self) -> Answered {
        let all = |is: fn(&Post) -> bool| self.posts.iter().all(is);
        if self.tabs > 0 {
            Answered::Unclear
        } else if self.posts.is_empty() {
            Answered::NoRequest
        } else if all(Post::is_refused) {
            Answered::Refused
        } else if all(|post| post.is_whole && (post.is_refused() || post.is_taken())) {
            Answered::Whole
        } else {
            Answered::Unclear
        }
    }

    /// Whether a file did not arrive. The page may send it again, so the last request with the file tells.
    pub fn has_lost_file(&self) -> bool {
        let last = self.posts.iter().rfind(|post| post.holds_file());
        self.has_lost_earlier || last.is_some_and(|post| matches!(post.status, Some(0 | 400..)))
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

#[cfg(test)]
mod heard_test;
