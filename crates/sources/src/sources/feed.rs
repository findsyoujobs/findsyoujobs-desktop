use quick_xml::events::{BytesStart, Event};
use quick_xml::{Reader, XmlVersion};
use url::Url;

use crate::board::{
    Address, Page, Pay, Rejected, Source, bad_reply, path, place, places, remote_from, whole,
};
use crate::http::{Reply, SourceError};
use crate::posting::{JobType, Posting, Workplace};
use crate::text::{moment, plain, unescape};

/// Any RSS or Atom feed of jobs, by the address that the user gives.
pub(crate) const SOURCE: Source = Source {
    name: "rss",
    address,
    page: whole,
    read,
    listing_limit: None,
    detail: None,
    unknown_board: None,
    after_company: None,
    lists_newest: true,
};

pub(crate) const WE_WORK_REMOTELY: Source = Source {
    name: "weworkremotely",
    address: |url| {
        (url.host_str() == Some("weworkremotely.com")).then(|| Address {
            board: "https://weworkremotely.com".to_string(),
            api: "https://weworkremotely.com/remote-jobs.rss".to_string(),
            company: String::new(),
        })
    },
    ..SOURCE
};

const FEEDS: &[&str] = &["rss", "feed", "atom"];
const ENDINGS: &[&str] = &[".rss", ".xml", ".atom", ".rdf"];
/// What stands between the role and the company in the titles of a feed, and whether the company comes first.
const MARKS: &[(&str, bool)] = &[(": ", true), (" at ", false), (" // ", false)];

/// Each element inside 1 item of the feed, by its lowercase name without a prefix, with its text.
type Item = Vec<(String, String)>;

fn address(url: &Url) -> Option<Address> {
    let parts = path(url);
    let last = parts.last().copied().unwrap_or_default().to_lowercase();
    let is_feed = ENDINGS.iter().any(|ending| last.ends_with(ending))
        || parts
            .iter()
            .any(|part| FEEDS.contains(&part.to_lowercase().as_str()))
        || url.query_pairs().any(|(name, _)| name == "feed");
    let mut board = url.clone();
    board.set_fragment(None);
    is_feed.then(|| Address {
        api: board.to_string(),
        board: board.into(),
        company: String::new(),
    })
}

fn read(_address: &Address, reply: &Reply) -> Result<Page, SourceError> {
    let (about, items) = items(reply)?;
    let is_remote = about.to_lowercase().contains("remote jobs");
    let has = |mark: &str| {
        let titles = items
            .iter()
            .filter(|item| first(item, &["title"]).contains(mark));
        titles.count() * 2 > items.len()
    };
    let mark = MARKS.iter().find(|(mark, _)| has(mark));
    let jobs = items.iter().map(|item| {
        let posting = posting(item, mark)?;
        Ok(match is_remote {
            true => Posting {
                workplace: Workplace::Remote,
                ..posting
            },
            false => posting,
        })
    });
    Ok(Page {
        jobs: jobs.collect(),
        ..Page::default()
    })
}

fn posting(item: &Item, mark: Option<&(&str, bool)>) -> Result<Posting, Rejected> {
    let title = first(item, &["title"]);
    let link = first(item, &["link"]);
    if link.is_empty() {
        return Err(Rejected {
            job: title.to_string(),
            reason: "missing field `link`".to_string(),
        });
    }
    let (role, company) = split(
        title,
        first(item, &["company", "companyname", "author", "name"]),
        mark,
    );
    let posted_text = first(item, &["pubdate", "published", "date", "updated"]);
    let amount = |name: &str| first(item, &[name]).parse().ok();
    Ok(Pay {
        min: amount("salary_min"),
        max: amount("salary_max"),
        currency: Some(first(item, &["salary_currency"]).to_string()),
        period: Some(first(item, &["salary_period"]).to_string()),
    }
    .add_to(Posting {
        url: Some(link.to_string()),
        title: role.to_string(),
        company: company.to_string(),
        location_text: location(item),
        job_types: JobType::from_text(first(item, &["type", "job_type", "employment_type"])),
        description: plain(first(
            item,
            &["encoded", "content", "description", "summary"],
        )),
        posted_at: moment(posted_text),
        posted_text: posted_text.to_string(),
        ..Posting::default()
    }))
}

/// The role and the company. The company has its own element, or it is in the title.
fn split<'a>(title: &'a str, company: &'a str, mark: Option<&(&str, bool)>) -> (&'a str, &'a str) {
    let named = mark.and_then(|(mark, company_is_first)| match company_is_first {
        true => title
            .split_once(mark)
            .map(|(company, role)| (role, company)),
        false => title.rsplit_once(mark),
    });
    match named {
        Some((role, in_title)) if company.is_empty() || company == in_title => (role, in_title),
        _ => (title, company),
    }
}

fn location(item: &Item) -> String {
    let all = |name: &'static str| {
        let named = item.iter().filter(move |(found, _)| found == name);
        places(named.map(|(_, text)| text.clone()))
    };
    let one = |name: &str| Some(first(item, &[name]).to_string());
    let city = one("city").filter(|city| city != "false");
    let within = place(city, None, one("country"));
    let stated = [
        all("location"),
        within,
        first(item, &["region"]).to_string(),
        all("locationrestriction"),
    ];
    remote_from(stated.into_iter().find(|text| !text.is_empty()))
}

/// The text of the first element that has 1 of the names and is not empty, in the order of the names.
fn first<'a>(item: &'a Item, names: &[&str]) -> &'a str {
    let named = |name: &&str| {
        let mut texts = item.iter().filter(|(found, _)| found == name);
        texts.find_map(|(_, text)| Some(text.trim()).filter(|text| !text.is_empty()))
    };
    names.iter().find_map(named).unwrap_or_default()
}

/// The titles before the first item, and the items. A feed writes them in 1 of 3 forms: RSS, Atom and RDF.
fn items(reply: &Reply) -> Result<(String, Vec<Item>), SourceError> {
    let mut reader = Reader::from_str(&reply.body);
    let (mut head, mut items) = (Item::new(), Vec::new());
    let (mut root, mut item): (_, Option<Item>) = (None, None);
    loop {
        let event = reader
            .read_event()
            .map_err(|broken| bad_reply(reply, broken))?;
        let text = match event {
            Event::Start(element) | Event::Empty(element) => {
                let name = element.local_name().as_ref().to_lowercase();
                if root.is_none() && !["rss", "feed", "rdf"].contains(&name.as_str()) {
                    break;
                }
                root.get_or_insert_with(|| name.clone());
                if ["item", "entry"].contains(&name.as_str()) {
                    item = Some(Item::new());
                } else {
                    let href = attribute(&element, "href").unwrap_or_default();
                    let is_other = attribute(&element, "rel").is_some_and(|rel| rel != "alternate");
                    let name = if is_other { String::new() } else { name };
                    item.as_mut().unwrap_or(&mut head).push((name, href));
                }
                continue;
            }
            Event::End(element) => {
                if ["item", "entry"].contains(&element.local_name().as_ref()) {
                    items.extend(item.take());
                }
                continue;
            }
            Event::Text(text) => text.xml10_content().into_owned(),
            Event::CData(text) => text.xml10_content().into_owned(),
            Event::GeneralRef(entity) => unescape(&format!("&{};", &*entity)).into_owned(),
            Event::Eof => break,
            _ => continue,
        };
        if let Some((_, last)) = item.as_mut().unwrap_or(&mut head).last_mut() {
            last.push_str(&text);
        }
    }
    match root {
        Some(_) => Ok((first(&head, &["title"]).to_string(), items)),
        None => Err(bad_reply(reply, "it is no feed")),
    }
}

fn attribute(element: &BytesStart<'_>, name: &str) -> Option<String> {
    let mut attributes = element.attributes().flatten();
    let found = attributes.find(|attribute| attribute.key.as_ref() == name)?;
    let value = found.normalized_value(XmlVersion::Implicit1_0).ok()?;
    Some(value.into_owned())
}
