use std::sync::LazyLock;

use regex::Regex;
use serde::Deserialize;
use url::Url;

use crate::board::{Address, Page, Rejected, Source, bad_reply, json, places, whole};
use crate::http::{Reply, SourceError};
use crate::place::names_a_place;
use crate::posting::{JobType, Posting, names_a_workplace};
use crate::salary::{Salary, pattern};
use crate::text::{moment, plain};
use crate::words::words;

pub(crate) const SOURCE: Source = Source {
    name: "hackernews",
    address,
    page: whole,
    read,
    listing_limit: None,
    detail: None,
    unknown_board: None,
    after_company: None,
    lists_newest: true,
};

const SEARCH: &str = "https://hn.algolia.com/api/v1/search_by_date";
/// The start of the title of the thread that the site opens each month for employers.
const THREAD: &str = "Ask HN: Who is hiring?";
/// The words of a comment's first line that say which part of it names the job.
const ROLES: &[&str] = &[
    "accountant",
    "administrator",
    "advocate",
    "analyst",
    "architect",
    "ceo",
    "closer",
    "coder",
    "consultant",
    "cto",
    "designer",
    "dev",
    "developer",
    "director",
    "eng",
    "engineer",
    "engineering",
    "executive",
    "fde",
    "founder",
    "generalist",
    "head",
    "intern",
    "lead",
    "manager",
    "marketer",
    "officer",
    "pm",
    "programmer",
    "recruiter",
    "rep",
    "representative",
    "researcher",
    "role",
    "scientist",
    "specialist",
    "sre",
    "strategist",
    "swe",
    "sysadmin",
    "technician",
    "tester",
    "vp",
    "writer",
];
static LINK: LazyLock<Regex> = LazyLock::new(|| pattern(r#"<a href="([^"]*)"[^>]*>[^<]*</a>"#));
static ADDRESS: LazyLock<Regex> = LazyLock::new(|| pattern(r"\s*\(?https?://\S*"));
static HOST: LazyLock<Regex> = LazyLock::new(|| pattern(r"^\S+\.[a-z]{2,}$"));

#[derive(Deserialize)]
struct Found<T> {
    hits: Vec<T>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Thread {
    #[serde(rename = "objectID")]
    id: String,
    title: Option<String>,
}

#[derive(Deserialize)]
struct Comment {
    #[serde(rename = "objectID")]
    id: String,
    parent_id: Option<u64>,
    story_id: Option<u64>,
    comment_text: Option<String>,
    created_at: Option<String>,
}

fn address(url: &Url) -> Option<Address> {
    (url.host_str() == Some("news.ycombinator.com")).then(|| Address {
        board: "https://news.ycombinator.com".to_string(),
        api: format!("{SEARCH}?tags=story,author_whoishiring&hitsPerPage=20"),
        company: String::new(),
    })
}

/// The first reply lists the site's own threads, the newest first. The second lists the comments of the newest one for
/// employers, where each comment on the thread itself is a job.
fn read(address: &Address, reply: &Reply) -> Result<Page, SourceError> {
    if reply.url.as_str() != address.api {
        let comments: Found<Comment> = json(reply)?;
        let on_the_thread = |comment: &Comment| comment.parent_id == comment.story_id;
        let comments = comments.hits.into_iter().filter(on_the_thread);
        return Ok(Page {
            jobs: comments.map(posting).collect(),
            ..Page::default()
        });
    }
    let threads: Found<Thread> = json(reply)?;
    let is_for_employers = |thread: &Thread| {
        let title = thread.title.as_deref();
        title.is_some_and(|title| title.starts_with(THREAD))
    };
    let newest = threads.hits.into_iter().find(is_for_employers);
    let newest = newest.ok_or_else(|| bad_reply(reply, format!("no thread is named {THREAD}")))?;
    Ok(Page {
        next: Some(format!(
            "{SEARCH}?tags=comment,story_{}&hitsPerPage=1000",
            newest.id
        )),
        ..Page::default()
    })
}

fn posting(comment: Comment) -> Result<Posting, Rejected> {
    let html = comment.comment_text.unwrap_or_default();
    let first_line = plain(html.split("<p>").next().unwrap_or_default());
    let description = plain(&LINK.replace_all(&html, "$1"));
    let posted_text = comment.created_at.unwrap_or_default();
    let posting = Posting {
        url: Some(format!(
            "https://news.ycombinator.com/item?id={}",
            comment.id
        )),
        description,
        posted_at: moment(&posted_text),
        posted_text,
        ..Posting::default()
    };
    named(&first_line, posting).ok_or_else(|| Rejected {
        job: Some(first_line)
            .filter(|line| !line.is_empty())
            .unwrap_or(comment.id),
        reason: "its first line names no role".to_string(),
    })
}

/// The posting with what the first line of the comment says, as in "Acme | Engineer | Berlin | ONSITE | Full-time".
/// The site asks for no order, so each part shows by its words what it is.
fn named(first_line: &str, posting: Posting) -> Option<Posting> {
    let without_address = |part: &str| ADDRESS.replace_all(part.trim(), "").trim().to_string();
    let mut parts = first_line.split('|').map(without_address);
    let company = parts.next()?;
    let parts: Vec<String> = parts.collect();
    let role = parts.iter().position(|part| names_a_role(part))?;
    let is_a_seeker = company.eq_ignore_ascii_case("seeking work");
    let pay = |part: &&String| Salary::from_text(part).is_some_and(|pay| pay.currency.is_some());
    let salary_text = parts.iter().find(pay).cloned().unwrap_or_default();
    (!company.is_empty() && !is_a_seeker).then(|| Posting {
        title: parts[role].clone(),
        company,
        location_text: place(&parts),
        job_types: JobType::from_text(&parts.join(" | ")),
        salary: Salary::from_text(&salary_text),
        salary_text,
        ..posting
    })
}

fn names_a_role(part: &str) -> bool {
    let named = words(part, &[]);
    let mut named = named.iter().map(|word| word.trim_end_matches('s'));
    !HOST.is_match(part) && named.any(|word| ROLES.contains(&word))
}

/// The parts that say where the work happens, and the place right before them, or right after them when they name none.
fn place(parts: &[String]) -> String {
    let is_plain = |part: &&String| {
        let is_known =
            names_a_role(part) || names_a_workplace(part) || part.is_empty() || HOST.is_match(part);
        !is_known && JobType::from_text(part).is_empty() && Salary::from_text(part).is_none()
    };
    let how: Vec<&String> = parts
        .iter()
        .filter(|part| names_a_workplace(part))
        .collect();
    let beside = match parts.iter().position(|part| names_a_workplace(part)) {
        Some(at) => {
            let before = at.checked_sub(1).and_then(|before| parts.get(before));
            let after = parts.get(at + 1).filter(|_| !names_a_place(&parts[at]));
            before.filter(is_plain).or(after.filter(is_plain))
        }
        None => parts.iter().find(is_plain),
    };
    places(beside.into_iter().chain(how).cloned())
}
