use findsyoujobs_sources::words::words;
use serde::Deserialize;
use serde::de::IntoDeserializer;
use serde::de::value::Error as UnknownAxis;

use super::{Axis, Factor, JobScore, Method, PostingText, Reason, ReasonKind, ScoreInput};
use crate::error::{CoreError, ErrorCode};
use crate::llm::{Kind, Message, Reply, Request, Role};

/// Rewritten from the old app's `sidecar/modules/scorer/score-job-skill.md` at `v0.5.9-beta`, which
/// carries parts of career-ops at `8369b40` (MIT, `THIRD_PARTY_NOTICES.md`).
const PROMPT: &str = include_str!("score.md");

/// The longest valid answer has fewer bytes than this, and the rest is room for a model that thinks before it writes.
const MAX_TOKENS: u32 = 4_096;
const MOST_REASONS_OF_A_KIND: usize = 3;
const MOST_TABLE_ROWS: usize = 12;
const TABLE_HEAD: usize = 2;

const HEADERS: [&str; 4] = [
    "===SCORE===",
    "===REASONS===",
    "===BREAKDOWN===",
    "===FACTORS===",
];

/// The posting comes last, so no line in it can end its block.
pub(super) fn request(input: &ScoreInput) -> Request {
    let posting = &input.posting;
    let mut text = format!("=== RESUME ===\n{}\n\n", input.resume.trim());
    text += &given("=== PREFERENCES ===\n", &input.preferences, "\n\n");
    text += &format!("=== POSTING ===\nTitle: {}\n", posting.title.trim());
    text += &given("Company: ", &posting.company, "\n");
    text += &given("Location: ", &posting.location, "\n");
    text += &format!("\n{}", posting.description.trim());
    Request {
        kind: Kind::Score,
        system: PROMPT.to_owned(),
        messages: vec![Message {
            role: Role::User,
            text,
        }],
        max_tokens: MAX_TOKENS,
    }
}

fn given(label: &str, value: &str, end: &str) -> String {
    match value.trim() {
        "" => String::new(),
        value => format!("{label}{value}{end}"),
    }
}

/// The score that a reply to [`request`] gives. A reason counts only if the posting has the words it
/// quotes, and a reply with no such reason is no score.
pub(super) fn read(reply: Reply, posting: &PostingText) -> Result<JobScore, CoreError> {
    let [score, reasons, breakdown, factors] = blocks(&reply.text);
    let of_posting = [
        &posting.title,
        &posting.company,
        &posting.location,
        &posting.description,
    ];
    let of_posting: Vec<_> = of_posting.map(|text| words(text, &[])).concat();
    let mut reasons: Vec<Reason> = reasons.lines().filter_map(reason).collect();
    reasons.retain(|reason| is_quoted(&reason.quote, &of_posting));
    let (mut fits, mut gaps): (Vec<_>, Vec<_>) = reasons
        .into_iter()
        .partition(|reason| reason.kind == ReasonKind::Fit);
    fits.truncate(MOST_REASONS_OF_A_KIND);
    gaps.truncate(MOST_REASONS_OF_A_KIND);
    fits.append(&mut gaps);
    if fits.is_empty() {
        return Err(unparseable("no reason quotes the posting"));
    }
    let breakdown_md = with_short_tables(breakdown.trim());
    if breakdown_md.is_empty() {
        return Err(unparseable("the reply has no breakdown"));
    }
    let mut factors: Vec<Factor> = factors.lines().filter_map(factor).collect();
    factors.sort_by_key(|factor| factor.axis);
    factors.dedup_by_key(|factor| factor.axis);
    Ok(JobScore {
        score: whole_score(&score)?,
        method: Method::Llm,
        reasons: fits,
        breakdown_md,
        factors,
        model: reply.model,
        cost_usd: reply.usage.cost_usd,
    })
}

/// The text under each header. A header counts only after the ones before it, so a header that the
/// model quotes from a posting is text.
fn blocks(reply: &str) -> [String; HEADERS.len()] {
    let reply = reply.trim();
    let reply = match reply.strip_suffix("```") {
        Some(inside) if reply.starts_with("```") => inside,
        _ => reply,
    };
    let mut blocks: [String; HEADERS.len()] = Default::default();
    let mut open: Option<usize> = None;
    for line in reply.lines() {
        let words: String = line.split_whitespace().collect();
        let first = open.map_or(0, |block| block + 1);
        if let Some(ahead) = HEADERS[first..].iter().position(|header| words == *header) {
            open = Some(first + ahead);
        } else if let Some(block) = open {
            blocks[block] += line;
            blocks[block] += "\n";
        }
    }
    blocks
}

fn whole_score(block: &str) -> Result<u8, CoreError> {
    let text = block.trim();
    let number = text.strip_suffix("/100").unwrap_or(text).trim_end();
    match number.parse() {
        Ok(score) if score <= 100 => Ok(score),
        Ok(score) => Err(unparseable(&format!("the score {score} is over 100"))),
        Err(error) => Err(unparseable(&format!("the score reads {text:?}: {error}"))),
    }
}

fn without_bullet(line: &str) -> &str {
    let line = line.trim();
    ["- ", "* ", "• "]
        .iter()
        .find_map(|bullet| line.strip_prefix(bullet))
        .unwrap_or(line)
        .trim()
}

/// `None` for a line that is not `fit | <the reason> | "<the posting's words>"`, or a gap in the
/// same form.
fn reason(line: &str) -> Option<Reason> {
    let (kind, rest) = without_bullet(line).split_once('|')?;
    let (text, quote) = rest.split_once('|')?;
    let kind = match kind.trim().to_lowercase().as_str() {
        "fit" => ReasonKind::Fit,
        "gap" => ReasonKind::Gap,
        _ => return None,
    };
    let quote = quote.trim().trim_matches(['"', '“', '”']);
    text.contains(char::is_alphanumeric).then(|| Reason {
        kind,
        text: text.trim().to_owned(),
        quote: quote.trim().to_owned(),
    })
}

/// Whether the posting has every part of the quote, word for word. "..." stands for words left out.
fn is_quoted(quote: &str, posting: &[String]) -> bool {
    let mut parts = quote
        .split("...")
        .flat_map(|part| part.split('…'))
        .map(|part| words(part, &[]))
        .filter(|part| !part.is_empty())
        .peekable();
    parts.peek().is_some()
        && parts.all(|part| posting.windows(part.len()).any(|words| words == part))
}

fn with_short_tables(markdown: &str) -> String {
    let mut rows = 0;
    let kept = markdown.lines().filter(|line| {
        rows = if line.trim_start().starts_with('|') {
            rows + 1
        } else {
            0
        };
        rows <= TABLE_HEAD + MOST_TABLE_ROWS
    });
    kept.collect::<Vec<_>>().join("\n")
}

/// `None` for a line that names no axis or no value from 0 to 1. The axis then stays absent, which
/// the app shows as not assessed.
fn factor(line: &str) -> Option<Factor> {
    let (axis, rest) = without_bullet(line).split_once(':')?;
    let (value, evidence) = rest.split_once('|').unwrap_or((rest, ""));
    let axis: Result<Axis, UnknownAxis> = Axis::deserialize(axis.trim().into_deserializer());
    let value: f64 = value.trim().parse().ok()?;
    (0.0..=1.0).contains(&value).then_some(Factor {
        axis: axis.ok()?,
        value,
        evidence: evidence.trim().to_owned(),
    })
}

fn unparseable(detail: &str) -> CoreError {
    CoreError::new(ErrorCode::ScoreUnparseable, detail)
}
