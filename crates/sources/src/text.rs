use std::borrow::Cow;

use quick_xml::escape::resolve_html5_entity;
use time::OffsetDateTime;
use time::format_description::well_known::{Rfc2822, Rfc3339};

const BLOCKS: &[&str] = &[
    "address",
    "article",
    "aside",
    "blockquote",
    "br",
    "dd",
    "div",
    "dl",
    "dt",
    "footer",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "header",
    "hr",
    "li",
    "main",
    "ol",
    "p",
    "pre",
    "section",
    "table",
    "tr",
    "ul",
];
const BULLET: &str = "- ";

/// The words of an HTML text, 1 line for each block and "- " before a list item.
///
/// It reads tags the way a browser does: an unclosed tag or comment hides the rest of the text.
pub fn plain(html: &str) -> String {
    let mut text = String::with_capacity(html.len());
    let mut item_is_empty = false;
    let mut rest = html;
    while let Some(start) = rest.find('<') {
        write(
            &mut text,
            &words_between_tags(&rest[..start]),
            &mut item_is_empty,
        );
        rest = &rest[start..];
        rest = match tag_name(rest) {
            Some(name) => {
                text.push_str(shown(&name));
                item_is_empty = match name.as_str() {
                    "li" => true,
                    "/li" | "/ul" | "/ol" => false,
                    _ => item_is_empty,
                };
                after_tag(rest, &name)
            }
            None => {
                write(&mut text, "<", &mut item_is_empty);
                &rest[1..]
            }
        };
    }
    write(&mut text, &words_between_tags(rest), &mut item_is_empty);
    let lines: Vec<String> = text
        .lines()
        .map(|line| line.split_whitespace().collect::<Vec<&str>>().join(" "))
        .filter(|line| !line.is_empty())
        .collect();
    lines.join("\n")
}

fn write(text: &mut String, words: &str, item_is_empty: &mut bool) {
    if *item_is_empty && !words.trim().is_empty() {
        text.push_str(BULLET);
        *item_is_empty = false;
    }
    text.push_str(words);
}

fn words_between_tags(text: &str) -> String {
    unescape(text).replace(['\n', '\r'], " ")
}

fn tag_name(tag: &str) -> Option<String> {
    let inside = &tag[1..];
    let name = inside.strip_prefix('/').unwrap_or(inside);
    if inside.starts_with(['!', '?']) {
        return Some("!".to_string());
    }
    if !name.starts_with(|letter: char| letter.is_ascii_alphabetic()) {
        return None;
    }
    let end =
        inside.find(|letter: char| !letter.is_ascii_alphanumeric() && !"/:-".contains(letter));
    Some(
        inside[..end.unwrap_or(inside.len())]
            .trim_end_matches('/')
            .to_ascii_lowercase(),
    )
}

fn shown(name: &str) -> &'static str {
    match name {
        "td" | "th" => " ",
        _ if BLOCKS.contains(&name.trim_start_matches('/')) => "\n",
        _ => "",
    }
}

fn after_tag<'a>(tag: &'a str, name: &str) -> &'a str {
    if tag.starts_with("<!--") {
        return tag.find("-->").map_or("", |end| &tag[end + 3..]);
    }
    let mut quote = None;
    let end = tag.find(|letter: char| match quote {
        Some(open) => {
            quote = quote.filter(|_| letter != open);
            false
        }
        None => {
            quote = Some(letter).filter(|letter| matches!(letter, '"' | '\''));
            letter == '>'
        }
    });
    let rest = end.map_or("", |end| &tag[end + 1..]);
    if !matches!(name, "script" | "style" | "title") {
        return rest;
    }
    let closing = |(start, _): &(usize, &str)| {
        let end = start + 2 + name.len();
        let named = rest.get(start + 2..end);
        named.is_some_and(|found| found.eq_ignore_ascii_case(name))
            && !rest[end..].starts_with(|letter: char| letter.is_ascii_alphanumeric())
    };
    rest.match_indices("</")
        .find(closing)
        .map_or("", |(start, _)| &rest[start..])
}

pub(crate) fn unescape(text: &str) -> Cow<'_, str> {
    if !text.contains('&') {
        return text.into();
    }
    let mut pieces = text.split('&');
    let mut plain = pieces.next().unwrap_or_default().to_string();
    for piece in pieces {
        match piece
            .split_once(';')
            .and_then(|(name, rest)| Some((entity(name)?, rest)))
        {
            Some((letters, rest)) => {
                plain.push_str(&letters);
                plain.push_str(rest);
            }
            None => {
                plain.push('&');
                plain.push_str(piece);
            }
        }
    }
    plain.into()
}

fn entity(name: &str) -> Option<String> {
    let Some(number) = name.strip_prefix('#') else {
        return resolve_html5_entity(name).map(str::to_string);
    };
    let code = match number.strip_prefix(['x', 'X']) {
        Some(hex) => u32::from_str_radix(hex, 16),
        None => number.parse(),
    };
    char::from_u32(code.ok()?)
        .filter(|letter| *letter != '\0')
        .map(String::from)
}

/// Reads a source's date as milliseconds since the Unix epoch. A date with no time is midnight UTC, and a time with no
/// zone is UTC.
pub fn moment(text: &str) -> Option<i64> {
    let text = text.trim();
    let utc = text
        .strip_suffix(" UTC")
        .map(|utc| format!("{}Z", utc.replace(' ', "T")));
    let moment = OffsetDateTime::parse(utc.as_deref().unwrap_or(text), &Rfc3339)
        .or_else(|_| OffsetDateTime::parse(text, &Rfc2822))
        .or_else(|_| OffsetDateTime::parse(&format!("{text}T00:00:00Z"), &Rfc3339))
        .or_else(|_| OffsetDateTime::parse(&format!("{text}Z"), &Rfc3339))
        .ok()?;
    i64::try_from(moment.unix_timestamp_nanos() / 1_000_000).ok()
}
