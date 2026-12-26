use std::iter;

const STYLE: &str = include_str!("../resume.css");
const ESCAPABLE: &str = "\\`*_{}[]()#+.!|<>@&~-";
const MOST_STYLED: usize = 999;
const LINKS: [&str; 4] = ["https:", "http:", "mailto:", "tel:"];

enum Block<'a> {
    Heading(usize, &'a str),
    List { ordered: bool, items: Vec<String> },
    Quote(Vec<&'a str>),
    Table(Vec<Vec<&'a str>>),
    Rule,
    Line(&'a str),
}

/// A whole HTML page of a resume in markdown, the one the app prints. It asks for nothing from
/// outside itself.
pub fn page(markdown: &str, title: &str) -> String {
    format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><title>{}</title><style>{STYLE}</style></head><body><article class=\"resume-page\">{}</article></body></html>",
        escaped(title),
        html(markdown)
    )
}

/// A resume in markdown as HTML. Every tag in it is the app's own: a tag in the text shows as text,
/// and a link is a link only for http, https, mailto and tel.
pub fn html(markdown: &str) -> String {
    blocks(markdown).iter().map(drawn).collect()
}

fn blocks(markdown: &str) -> Vec<Block<'_>> {
    let mut found: Vec<Block<'_>> = Vec::new();
    let mut is_open = false;
    for line in markdown.lines() {
        let text = line.trim();
        if text.is_empty() {
            is_open = false;
            continue;
        }
        let open = found.last_mut().filter(|_| is_open);
        is_open = true;
        let next = if let Some((level, title)) = heading(line) {
            Block::Heading(level, title)
        } else if is_rule(text) {
            Block::Rule
        } else if let Some((ordered, point)) = item(text) {
            match open {
                Some(Block::List { ordered: is, items }) if *is == ordered => {
                    items.push(point.to_owned());
                    continue;
                }
                _ => Block::List {
                    ordered,
                    items: vec![point.to_owned()],
                },
            }
        } else if let Some(quoted) = line.strip_prefix('>') {
            match open {
                Some(Block::Quote(lines)) => {
                    lines.push(quoted.trim());
                    continue;
                }
                _ => Block::Quote(vec![quoted.trim()]),
            }
        } else if line.starts_with('|') {
            let row = text.trim_start_matches('|');
            let row = row.strip_suffix('|').unwrap_or(row);
            let cells = row.split('|').map(str::trim).collect();
            match open {
                Some(Block::Table(rows)) => {
                    if !text.chars().all(|c| "|:- ".contains(c)) {
                        rows.push(cells);
                    }
                    continue;
                }
                _ => Block::Table(vec![cells]),
            }
        } else {
            match open {
                Some(Block::List { items, .. }) if line.starts_with("  ") => {
                    if let Some(last) = items.last_mut() {
                        last.push(' ');
                        last.push_str(text);
                    }
                    continue;
                }
                _ => Block::Line(text),
            }
        };
        found.push(next);
    }
    found
}

fn heading(line: &str) -> Option<(usize, &str)> {
    let title = line.trim_start_matches('#');
    let level = line.len() - title.len();
    let is_marked = (1..=6).contains(&level) && title.starts_with([' ', '\t']);
    is_marked.then(|| (level, title.trim()))
}

fn is_rule(line: &str) -> bool {
    let mut marks = line.chars().filter(|c| !c.is_whitespace());
    let first = marks.next();
    first.is_some_and(|mark| "-*_".contains(mark) && marks.clone().all(|other| other == mark))
        && marks.count() >= 2
}

/// The text of a list item, and whether the list counts its items.
pub(crate) fn item(line: &str) -> Option<(bool, &str)> {
    let spaced = |rest: &str| rest.starts_with([' ', '\t']) && !rest.trim().is_empty();
    if let Some(rest) = line
        .strip_prefix(['-', '*', '+', '•'])
        .filter(|rest| spaced(rest))
    {
        return Some((false, rest.trim()));
    }
    let rest = line.trim_start_matches(|c: char| c.is_ascii_digit());
    let digits = line.len() - rest.len();
    let rest = rest.strip_prefix(['.', ')']).filter(|rest| spaced(rest))?;
    (1..=3).contains(&digits).then(|| (true, rest.trim()))
}

fn drawn(block: &Block<'_>) -> String {
    let each = |tag: &str, texts: &mut dyn Iterator<Item = &str>| {
        texts
            .map(|text| format!("<{tag} dir=\"auto\">{}</{tag}>", inline(text)))
            .collect::<String>()
    };
    match block {
        Block::Heading(level, text) => {
            let tag = format!("h{}", level.min(&4));
            each(&tag, &mut iter::once(*text))
        }
        Block::List { ordered, items } => {
            let tag = if *ordered { "ol" } else { "ul" };
            let items = each("li", &mut items.iter().map(String::as_str));
            format!("<{tag}>{items}</{tag}>")
        }
        Block::Quote(lines) => {
            let lines = each("p", &mut lines.iter().copied());
            format!("<blockquote>{lines}</blockquote>")
        }
        Block::Table(rows) => {
            let rows = rows.iter();
            let rows = rows.map(|cells| each("td", &mut cells.iter().copied()));
            let rows: String = rows.map(|cells| format!("<tr>{cells}</tr>")).collect();
            format!("<table><tbody>{rows}</tbody></table>")
        }
        Block::Rule => "<hr>".to_owned(),
        Block::Line(text) => each("p", &mut iter::once(*text)),
    }
}

fn inline(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find(['*', '`', '[', '\\']) {
        out.push_str(&escaped(&rest[..at]));
        rest = &rest[at..];
        rest = match styled(rest) {
            Some((drawn, after)) => {
                out.push_str(&drawn);
                after
            }
            None => {
                let marks = if rest.starts_with("**") { 2 } else { 1 };
                out.push_str(&rest[..marks]);
                &rest[marks..]
            }
        };
    }
    out + &escaped(rest)
}

/// The piece of markdown that `text` starts with, drawn, and what comes after it.
fn styled(text: &str) -> Option<(String, &str)> {
    if let Some(inside) = text.strip_prefix("**") {
        let (bold, after) = until(inside, "**")?;
        return Some((format!("<strong>{}</strong>", inline(bold)), after));
    }
    if let Some(inside) = text.strip_prefix('*') {
        let (words, after) = until(inside, "*")?;
        let is_italic = !words.starts_with(char::is_whitespace);
        return is_italic.then(|| (format!("<em>{}</em>", inline(words)), after));
    }
    if let Some(inside) = text.strip_prefix('`') {
        let (code, after) = until(inside, "`")?;
        return Some((format!("<code>{}</code>", escaped(code)), after));
    }
    if let Some(inside) = text.strip_prefix('\\') {
        let mark = inside
            .chars()
            .next()
            .filter(|mark| ESCAPABLE.contains(*mark))?;
        return Some((escaped(&mark.to_string()), &inside[mark.len_utf8()..]));
    }
    let (label, rest) = until(text.strip_prefix('[')?, "](")?;
    let (target, after) = until(rest, ")")?;
    let is_link = !label.contains(']')
        && !target.contains(char::is_whitespace)
        && LINKS.iter().any(|scheme| {
            let start = target.get(..scheme.len());
            start.is_some_and(|start| start.eq_ignore_ascii_case(scheme))
        });
    is_link.then(|| {
        let link = format!("<a href=\"{}\">{}</a>", escaped(target), inline(label));
        (link, after)
    })
}

/// What stands before `mark` and after it. A mark further away than a line of a resume is text.
fn until<'t>(text: &'t str, mark: &str) -> Option<(&'t str, &'t str)> {
    let near = text
        .char_indices()
        .nth(MOST_STYLED)
        .map_or(text, |(end, _)| &text[..end]);
    let at = near.find(mark).filter(|at| *at > 0)?;
    Some((&text[..at], &text[at + mark.len()..]))
}

fn escaped(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ if c.is_whitespace() => out.push(' '),
            _ if c.is_control() => {}
            _ => out.push(c),
        }
    }
    out
}
