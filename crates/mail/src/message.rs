use std::collections::BTreeSet;
use std::sync::LazyLock;

use mail_parser::MessageParser;
use regex::Regex;
use url::Url;

use crate::senders::is_hiring;

/// The lines above a mail that say who sent it and what it is about. A mail with a broken line has
/// an empty text there.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Headers {
    pub message_id: Option<String>,
    /// The sender's address in lowercase, or an empty text when the mail names none.
    pub sender: String,
    pub sender_name: String,
    pub subject: String,
}

impl Headers {
    pub fn read(raw: &[u8]) -> Self {
        let parser = MessageParser::default();
        let Some(message) = parser.parse_headers(raw) else {
            return Self::default();
        };
        let sender = message.from().and_then(|from| from.first());
        let text = |text: Option<&str>| text.unwrap_or_default().trim().to_owned();
        Self {
            message_id: message.message_id().map(str::to_owned),
            sender: text(sender.as_ref().and_then(|sender| sender.address())).to_lowercase(),
            sender_name: text(sender.as_ref().and_then(|sender| sender.name())),
            subject: text(message.subject()),
        }
    }

    /// The part of the sender's address after the `@`.
    pub fn domain(&self) -> &str {
        self.sender
            .rsplit_once('@')
            .map_or("", |(_, domain)| domain)
    }

    /// Whether a system that employers answer applicants with sent it.
    pub fn is_from_hiring(&self) -> bool {
        is_hiring(self.domain())
    }
}

/// A whole mail. The app reads it and never keeps its text.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Mail {
    pub headers: Headers,
    /// What the sender wrote, without the older mails quoted below it.
    pub text: String,
    /// Every web link in it, and each link that another one carries inside it.
    pub links: Vec<Url>,
}

static LINK: LazyLock<Regex> = LazyLock::new(|| pattern(r#"https?://[^\s"'<>)\]]+"#));
static QUOTE: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r"(?m)^\s*(?:On .{4,120}(?:\n.{0,80})?wrote:|Am .{4,120} schrieb.*:|Le .{4,120} a écrit.*:|El .{4,120} escribió:|-{2,} ?(?:Original Message|Forwarded message).*)\s*$",
    )
});

#[expect(
    clippy::unwrap_used,
    reason = "each pattern is a constant, and the tests run every one"
)]
pub(crate) fn pattern(text: &str) -> Regex {
    Regex::new(text).unwrap()
}

impl Mail {
    pub fn read(raw: &[u8]) -> Self {
        let headers = Headers::read(raw);
        let parser = MessageParser::default();
        let Some(message) = parser.parse(raw) else {
            return Self {
                headers,
                ..Self::default()
            };
        };
        let whole: Vec<_> = message.text_bodies().collect();
        let whole = whole.join("\n").replace("\r\n", "\n");
        let html: Vec<_> = message.html_bodies().collect();
        let links = links(&[&whole, &unescaped(&html.join("\n"))]);
        Self {
            headers,
            text: unquoted(&whole),
            links,
        }
    }
}

fn unescaped(html: &str) -> String {
    let marks = [
        ("&gt;", ">"),
        ("&lt;", "<"),
        ("&quot;", "\""),
        ("&#39;", "'"),
        ("&amp;", "&"),
    ];
    marks.iter().fold(html.to_owned(), |html, (escaped, mark)| {
        html.replace(escaped, mark)
    })
}

fn unquoted(text: &str) -> String {
    let own = QUOTE
        .find(text)
        .map_or(text, |quote| &text[..quote.start()]);
    let lines = own
        .lines()
        .filter(|line| !line.trim_start().starts_with('>'));
    lines.collect::<Vec<_>>().join("\n")
}

fn links(texts: &[&str]) -> Vec<Url> {
    let mut seen = BTreeSet::new();
    let mut links = Vec::new();
    let mut keep = |url: Url| {
        if seen.insert(url.to_string()) {
            links.push(url);
        }
    };
    for found in texts.iter().flat_map(|text| LINK.find_iter(text)) {
        let Ok(url) = Url::parse(
            found
                .as_str()
                .trim_end_matches(['.', ',', ';', ':', '!', '?']),
        ) else {
            continue;
        };
        let inside = url.query_pairs().filter_map(|(_, value)| web(&value));
        inside.for_each(&mut keep);
        keep(url);
    }
    links
}

fn web(text: &str) -> Option<Url> {
    Url::parse(text)
        .ok()
        .filter(|url| matches!(url.scheme(), "http" | "https"))
}
