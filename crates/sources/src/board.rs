use std::collections::HashSet;
use std::fmt;

use serde::de::DeserializeOwned;
use serde_json::Value;
use url::Url;

use crate::canonical::canonical_url;
use crate::http::{Agent, Http, Reply, SourceError, web_address};
use crate::place::names_a_place;
use crate::posting::{Posting, Workplace};
use crate::salary::{Period, Salary};
use crate::sources::{
    arbeitnow, ashby, bamboohr, breezy, feed, greenhouse, hackernews, lever, personio, recruitee,
    remoteok, remotive, smartrecruiters, teamtailor, workable, workday,
};
use crate::text::plain;

/// 1 kind of job board the app reads.
#[derive(Debug)]
pub struct Source {
    pub name: &'static str,
    pub(crate) address: fn(&Url) -> Option<Address>,
    pub(crate) page: fn(&Address, usize) -> Request,
    pub(crate) read: fn(&Address, &Reply) -> Result<Page, SourceError>,
    pub(crate) listing_limit: Option<usize>,
    pub(crate) detail: Option<Detail>,
    /// Where the site sends the link of a board it does not know, for a source that lists such a board as empty.
    pub(crate) unknown_board: Option<&'static str>,
    /// What the title of a board's page says after the company's name, for a source whose jobs name no company.
    pub(crate) after_company: Option<&'static str>,
    /// Whether it lists the newest jobs of many companies.
    pub(crate) lists_newest: bool,
}

/// Every kind of job board the app reads. A new kind is a row here and a module that reads it.
pub static SOURCES: &[Source] = &[
    greenhouse::SOURCE,
    lever::SOURCE,
    ashby::SOURCE,
    workday::SOURCE,
    smartrecruiters::SOURCE,
    workable::SOURCE,
    bamboohr::SOURCE,
    breezy::SOURCE,
    personio::SOURCE,
    recruitee::SOURCE,
    teamtailor::SOURCE,
    remoteok::SOURCE,
    remotive::SOURCE,
    arbeitnow::SOURCE,
    hackernews::SOURCE,
    feed::WE_WORK_REMOTELY,
    feed::SOURCE,
];

/// Whether the source of this name lists the newest jobs of many companies, as an open board and a job board in Chrome
/// do. A job that leaves such a list can still be open, and the source gives its text no more.
pub fn lists_newest(source: &str) -> bool {
    let mut whole = SOURCES.iter().filter(|known| !known.lists_newest);
    !whole.any(|known| known.name == source)
}

/// Whether the source of this name is an open board: a site of its own with the newest jobs of many companies. A feed
/// that the user follows by its address is none.
pub fn is_open_board(source: &str) -> bool {
    let mut newest = SOURCES.iter().filter(|known| known.lists_newest);
    source != feed::SOURCE.name && newest.any(|known| known.name == source)
}

#[derive(Debug)]
pub(crate) struct Detail {
    pub address: fn(&Address, &str) -> Option<String>,
    pub read: fn(&Reply, Posting) -> Result<Posting, SourceError>,
}

#[derive(Clone, Debug)]
pub(crate) struct Address {
    pub board: String,
    pub api: String,
    pub company: String,
}

pub(crate) enum Request {
    Get(String),
    Post(String, Value),
}

#[derive(Default)]
pub(crate) struct Page {
    pub jobs: Vec<Result<Posting, Rejected>>,
    pub total: Option<usize>,
    /// The address of the page after it, for a source that numbers its pages itself.
    pub next: Option<String>,
}

/// 1 employer's job board.
#[derive(Clone, Debug)]
pub struct Board {
    pub source: &'static Source,
    /// The bare link of the board, which every link into it shares.
    pub url: String,
    address: Address,
}

/// A job the source listed and the app couldn't read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rejected {
    /// The job's title, or the end of its link when it has no title.
    pub job: String,
    pub reason: String,
}

/// What 1 read of a board gave.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Listing {
    pub postings: Vec<Posting>,
    pub rejected: Vec<Rejected>,
    /// Why the app does not have the whole board.
    pub stopped_by: Option<SourceError>,
    links: HashSet<Option<String>>,
    /// How many jobs the pages so far held, the repeated ones too.
    read: usize,
    total: usize,
    next: Option<String>,
    is_at_end: bool,
}

impl Listing {
    /// True when this is every job on the board, so a job that is neither here nor among the rejected ones is closed.
    pub fn is_complete(&self) -> bool {
        self.stopped_by.is_none()
    }

    /// How many jobs it has, those the app can't read too.
    pub fn jobs(&self) -> usize {
        self.postings.len() + self.rejected.len()
    }

    /// The error of a board at `url` that listed jobs, when the app can't read 1 of them.
    pub fn none_readable(&self, url: &str) -> Option<SourceError> {
        let first = self.rejected.first();
        first
            .filter(|_| self.links.is_empty())
            .map(|first| SourceError::NoneReadable {
                url: url.to_string(),
                listed: self.jobs(),
                reason: first.reason.clone(),
            })
    }

    /// Adds the jobs whose links it does not have.
    pub(crate) fn add(&mut self, jobs: impl IntoIterator<Item = Result<Posting, Rejected>>) {
        for job in jobs {
            match job {
                Ok(posting) if self.links.insert(posting.url.clone()) => {
                    self.postings.push(posting)
                }
                Ok(_) => {}
                Err(rejected) => self.rejected.push(rejected),
            }
        }
    }
}

impl Board {
    /// The board a link leads into.
    pub fn find(url: &str) -> Result<Board, SourceError> {
        let link = web_address(url)?;
        SOURCES
            .iter()
            .find_map(|source| {
                let address = (source.address)(&link)?;
                Some(Board {
                    source,
                    url: address.board.clone(),
                    address,
                })
            })
            .ok_or_else(|| SourceError::UnknownBoard {
                url: url.to_string(),
            })
    }

    /// The company's name on the board's own page, or `None` when that page names nobody or the board's jobs name
    /// the company themselves.
    pub async fn company(&self, http: &Http) -> Result<Option<String>, SourceError> {
        let Some(after) = self.source.after_company else {
            return Ok(None);
        };
        let page = match http.get(&self.url, Agent::App).await {
            Err(SourceError::Status {
                status: 404 | 410, ..
            }) => return Ok(None),
            page => page?,
        };
        let title = page.body.split_once("<title>");
        let title = title.and_then(|(_, rest)| rest.split_once("</title>"));
        let title = title.map_or_else(String::new, |(title, _)| plain(title));
        let name = title.strip_suffix(after).unwrap_or(&title).trim();
        Ok((!name.is_empty()).then(|| name.to_owned()))
    }

    /// Every job on the board. A source with short listings leaves the description to [`Board::detail`].
    ///
    /// An error on the first page is the board's error. After that the pages already read are kept, and the listing
    /// says what stopped it.
    pub async fn list(&self, http: &Http) -> Result<Listing, SourceError> {
        let first = self.page(http, &Listing::default()).await;
        let page = first.map_err(|broken| self.closed(broken))?;
        if let Some(elsewhere) = self.source.unknown_board
            && page.total == Some(0)
            && http.get(&self.url, Agent::App).await?.url.as_str() == elsewhere
        {
            return Err(SourceError::BoardClosed {
                url: self.url.clone(),
            });
        }
        let mut listing = Listing {
            total: page.total.unwrap_or_default(),
            ..Listing::default()
        };
        self.add(&mut listing, page);
        self.go_on(&mut listing, http).await;
        Ok(listing)
    }

    /// Reads a list on to its end, from the page that the last read of it did not get.
    pub async fn go_on(&self, listing: &mut Listing, http: &Http) {
        while !listing.is_at_end {
            http.page_pause().await;
            match self.page(http, listing).await {
                Ok(page) => self.add(listing, page),
                Err(broken) => {
                    listing.stopped_by = Some(broken);
                    return;
                }
            }
        }
        let is_cut =
            listing.jobs() < listing.total || self.source.listing_limit == Some(listing.read);
        listing.stopped_by = listing.none_readable(&self.url).or_else(|| {
            is_cut.then(|| SourceError::Incomplete {
                url: self.url.clone(),
                listed: listing.jobs(),
            })
        });
    }

    fn add(&self, listing: &mut Listing, page: Page) {
        let (known, listed) = (listing.jobs(), page.jobs.len());
        listing.read += listed;
        let (source, company) = (self.source.name, &self.address.company);
        let finished = |posting| finish(posting, source, &self.url, company);
        listing.add(page.jobs.into_iter().map(|job| job.and_then(finished)));
        let has_new = listing.jobs() > known;
        listing.is_at_end = match page.next {
            Some(_) => listed > 0 && !has_new,
            None => listing.read >= listing.total || !has_new,
        };
        listing.next = page.next;
    }

    /// The job with everything its own page adds. A source with whole listings returns it as it is.
    pub async fn detail(&self, posting: Posting, http: &Http) -> Result<Posting, SourceError> {
        let Some(detail) = &self.source.detail else {
            return Ok(posting);
        };
        let link = posting.url.clone().unwrap_or_default();
        let address =
            (detail.address)(&self.address, &link).ok_or_else(|| SourceError::BadUrl {
                url: link,
                reason: format!("it is not a job on {}", self.url),
            })?;
        http.page_pause().await;
        let reply = match http.get(&address, Agent::App).await {
            Err(SourceError::Status {
                status: 404 | 410, ..
            }) => return Err(gone(&posting)),
            reply => reply?,
        };
        Ok(with_workplace((detail.read)(&reply, posting)?))
    }

    /// 1 job as the board has it now, with its text. On a source whose list holds the texts, the app reads the whole
    /// list again.
    pub async fn read_again(&self, posting: Posting, http: &Http) -> Result<Posting, SourceError> {
        if self.source.detail.is_some() {
            return self.detail(posting, http).await;
        }
        let listing = self.list(http).await?;
        let mut listed = listing.postings.into_iter();
        let found = listed.find(|listed| listed.url == posting.url);
        found.ok_or(listing.stopped_by.unwrap_or(gone(&posting)))
    }

    /// The page after the ones that the listing has.
    async fn page(&self, http: &Http, listing: &Listing) -> Result<Page, SourceError> {
        let numbered = || (self.source.page)(&self.address, listing.read);
        let reply = match listing.next.clone().map_or_else(numbered, Request::Get) {
            Request::Get(url) => http.get(&url, Agent::App).await?,
            Request::Post(url, body) => http.post_json(&url, &body).await?,
        };
        (self.source.read)(&self.address, &reply)
    }

    fn closed(&self, broken: SourceError) -> SourceError {
        match broken {
            SourceError::Status {
                status: 404 | 410, ..
            } => SourceError::BoardClosed {
                url: self.url.clone(),
            },
            other => other,
        }
    }
}

/// The posting as every source gives it, or why the app can't read it. A job that names no company is of `company`.
pub(crate) fn finish(
    posting: Posting,
    source: &'static str,
    board_url: &str,
    company: &str,
) -> Result<Posting, Rejected> {
    let link = posting.url.unwrap_or_default();
    let title = plain(&posting.title);
    if title.is_empty() {
        return Err(Rejected {
            job: link,
            reason: "the title is empty".to_string(),
        });
    }
    let url = canonical_url(&link).map_err(|broken| Rejected {
        job: title.clone(),
        reason: broken.to_string(),
    })?;
    let company = Some(posting.company.trim())
        .filter(|name| !name.is_empty())
        .unwrap_or(company);
    if company.is_empty() {
        return Err(Rejected {
            job: title,
            reason: "the company is empty".to_string(),
        });
    }
    Ok(with_workplace(Posting {
        url: Some(url),
        title,
        company: company.to_string(),
        source,
        board_url: Some(board_url.to_string()),
        ..posting
    }))
}

fn gone(posting: &Posting) -> SourceError {
    SourceError::PostingGone {
        url: posting.url.clone().unwrap_or_default(),
    }
}

fn with_workplace(posting: Posting) -> Posting {
    let workplace = match posting.workplace {
        Workplace::Unknown => Workplace::from_text(&posting.location_text, &posting.title),
        stated => stated,
    };
    Posting {
        workplace,
        ..posting
    }
}

pub(crate) fn whole(address: &Address, _start: usize) -> Request {
    Request::Get(address.api.clone())
}

pub(crate) fn path(url: &Url) -> Vec<&str> {
    url.path_segments()
        .into_iter()
        .flatten()
        .filter(|part| !part.is_empty())
        .collect()
}

pub(crate) fn tenant<'a>(url: &'a Url, domain: &str) -> Option<&'a str> {
    let tenant = url.host_str()?.strip_suffix(domain)?.strip_suffix('.')?;
    let own = ["www", "app", "api"].contains(&tenant);
    (!own).then(|| tenant.split('.').next()).flatten()
}

pub(crate) fn bad_reply(reply: &Reply, reason: impl fmt::Display) -> SourceError {
    SourceError::BadReply {
        url: reply.url.to_string(),
        reason: reason.to_string(),
    }
}

pub(crate) fn json<T: DeserializeOwned>(reply: &Reply) -> Result<T, SourceError> {
    serde_json::from_str(&reply.body).map_err(|broken| bad_reply(reply, broken))
}

pub(crate) fn xml<T: DeserializeOwned>(reply: &Reply) -> Result<T, SourceError> {
    quick_xml::de::from_str(&reply.body).map_err(|broken| bad_reply(reply, broken))
}

pub(crate) fn jobs<T: DeserializeOwned>(
    rows: Vec<Value>,
    names: [&str; 2],
    read: impl Fn(T) -> Posting,
) -> Vec<Result<Posting, Rejected>> {
    rows.into_iter()
        .map(|row| {
            let name = names
                .iter()
                .find_map(|name| row[*name].as_str())
                .map_or_else(|| "a job with no name".to_string(), plain);
            let job = serde_json::from_value(row);
            job.map(&read).map_err(|broken| Rejected {
                job: name,
                reason: broken.to_string(),
            })
        })
        .collect()
}

pub(crate) fn section(heading: &str, html: &str) -> String {
    format!("<p>{heading}</p>{html}<br>")
}

pub(crate) fn place(
    city: Option<String>,
    region: Option<String>,
    country: Option<String>,
) -> String {
    let city = city.filter(|city| Some(city) != country.as_ref());
    joined([city, region, country].into_iter().flatten(), ", ")
}

/// Ends the place text of a job whose places come from its link or its offices. They never prove that it has no other.
pub(crate) const PERHAPS_MORE: &str = "possibly more locations";

/// The place text. When it names no place, as "Remote" does, it gets the one that the board states beside it.
/// "Anywhere" needs none.
pub(crate) fn place_beside(text: String, stated: String) -> String {
    if names_a_place(&text) || text.to_lowercase().contains("anywhere") {
        return text;
    }
    joined([text, stated], ", ")
}

pub(crate) fn places(all: impl IntoIterator<Item = String>) -> String {
    joined(all, "; ")
}

/// The place text of a remote job that anyone may do from anywhere, in the 1 word for it that the app reads.
pub(crate) fn remote_from(text: Option<String>) -> String {
    let text = text.unwrap_or_default();
    match text.trim().to_lowercase().as_str() {
        "worldwide" | "anywhere in the world" => "Anywhere".to_string(),
        _ => text,
    }
}

fn joined(parts: impl IntoIterator<Item = String>, between: &str) -> String {
    let parts: Vec<String> = parts
        .into_iter()
        .map(|part| part.trim().to_string())
        .filter(|part| !part.is_empty())
        .collect();
    parts.join(between)
}

pub(crate) fn only_workplace(remote: bool, hybrid: bool, onsite: bool) -> Workplace {
    match (remote, hybrid, onsite) {
        (true, false, false) => Workplace::Remote,
        (false, true, false) => Workplace::Hybrid,
        (false, false, true) => Workplace::Onsite,
        _ => Workplace::Unknown,
    }
}

pub(crate) struct Pay {
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub currency: Option<String>,
    pub period: Option<String>,
}

impl Pay {
    pub fn add_to(self, posting: Posting) -> Posting {
        let amounts: Vec<String> = [self.min, self.max]
            .iter()
            .flatten()
            .map(f64::to_string)
            .collect();
        if amounts.is_empty() {
            return posting;
        }
        let (currency, period) = (
            self.currency.unwrap_or_default(),
            self.period.unwrap_or_default(),
        );
        let salary_text = joined(
            [amounts.join(" to "), currency.clone(), period.clone()],
            " ",
        );
        let salary = Period::named(&period)
            .and_then(|period| Salary::yearly(self.min, self.max, Some(&currency), period));
        Posting {
            salary_text,
            salary,
            ..posting
        }
    }
}
