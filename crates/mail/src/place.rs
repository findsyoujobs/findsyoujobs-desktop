//! Which application a mail is about. A wrong answer moves the wrong application, so a doubt is no
//! answer: the mail then stands beside each application it may be about, and moves none.

use std::iter;
use std::sync::LazyLock;

use findsyoujobs_sources::board::Board;
use findsyoujobs_sources::canonical::canonical_url;
use regex::Regex;
use url::Url;

use crate::message::{Headers, Mail, pattern};
use crate::senders::{is_shared, is_under};
use crate::sort::SENTENCE;
use crate::tokens::{Token, company_key, is_title_in, names, signs_as, tokens};

/// An application that was under way when the mail came.
#[derive(Clone, Debug, Default)]
pub struct Tracked {
    pub id: String,
    pub company: String,
    pub title: String,
    pub location: String,
    /// The link of its posting.
    pub url: Option<String>,
    /// The senders, address and name, that the candidate said write about it.
    pub senders: Vec<(String, String)>,
}

/// What ties a mail to an application.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rule {
    /// The mail holds a link to the posting, or to the employer's job board.
    Link,
    /// The employer's own domain sent it.
    Domain,
    /// The sender signs with the employer's name, or a hiring system names the employer in the
    /// subject, or 1 sentence names both the employer and the job.
    Name,
    /// The candidate said that this sender writes about it.
    Sender,
}

/// The applications a mail may be about.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Placed {
    pub beside: Vec<(String, Rule)>,
    /// The mail is about the 1 application in `beside`, with no doubt.
    pub is_sure: bool,
}

/// How a role that a mail names compares with the title of a job.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Fit {
    Same,
    /// The mail names it in fewer words.
    Shorter,
    Other,
}

struct Known<'a> {
    job: &'a Tracked,
    company: Vec<String>,
    title: Vec<String>,
    rule: Rule,
}

/// The sentences after the subject that say what a mail is about. Further down, it may name other jobs.
const OPENING: usize = 3;

const LEVELS: &[&str] = &[
    "junior",
    "jr",
    "senior",
    "sr",
    "staff",
    "principal",
    "lead",
    "head",
    "chief",
    "director",
    "manager",
    "intern",
    "internship",
    "associate",
    "graduate",
    "trainee",
    "i",
    "ii",
    "iii",
    "iv",
];

/// Words beside a title that name no other role.
const ASIDE: &[&str] = &[
    "a",
    "all",
    "an",
    "contract",
    "d",
    "f",
    "fmd",
    "full",
    "fulltime",
    "gender",
    "genders",
    "gn",
    "h",
    "hybrid",
    "m",
    "mfd",
    "mwd",
    "on",
    "onsite",
    "our",
    "part",
    "permanent",
    "remote",
    "site",
    "the",
    "time",
    "w",
    "wmd",
    "x",
    "your",
    "job",
    "opening",
    "opportunity",
    "poste",
    "position",
    "puesto",
    "role",
    "stelle",
    "vacancy",
];

/// Nouns that end or start a job title, so a part of a subject with 1 of them names a role.
const ROLES: &[&str] = &[
    "accountant",
    "administrator",
    "advocate",
    "analyst",
    "architect",
    "assistant",
    "consultant",
    "coordinator",
    "designer",
    "developer",
    "devops",
    "director",
    "engineer",
    "entwickler",
    "head",
    "ingenieur",
    "intern",
    "manager",
    "officer",
    "producer",
    "programmer",
    "recruiter",
    "representative",
    "researcher",
    "scientist",
    "specialist",
    "strategist",
    "technician",
    "tester",
    "writer",
];

/// Words that make a role 1 of the people who hire, as in "a call with the hiring manager".
const STAFF: &[&str] = &[
    "hiring",
    "hr",
    "recruiter",
    "recruiting",
    "recruitment",
    "talent",
    "people",
];

static ROLE: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    [
        r"(?i:\b(?:for|to|in|about|as) (?:the |our |a |an |this )?)([\p{L}0-9][^.;:!?\n]{2,90}?)(?i: (?:position|role|opening|job|opportunity|vacancy)\b)",
        r"(?i:\b(?:position|role|job|opening) (?:of|as|for) (?:the |a |an |our )?)([\p{L}0-9][^.;:!?\n]{2,90}?)(?i:(?: (?:at|with|here|in)\b)|[.,;:!?\n]|$)",
        r"(?i:\b(?:position|role|job|opening|title): *)([\p{L}0-9][^.;:!?\n]{2,90}?)(?:[.;!?\n]|$)",
        r"(?i:\b(?:application|applying|applied|apply|candidacy|interview|interest|bewerbung|candidature|candidatura|postuler|interesse)\b[^.;:!?\n]{0,40}? (?:for|as|als|pour|para|per|como|comme|in|auf) (?:the |our |a |an |die stelle als |die position als |le poste de |el puesto de |la posizione di )?)([\p{L}0-9][^.;:!?\n]{2,90}?)(?i:(?: (?:at|with|bei|chez|en|presso|bij|em|has|is|was|and)\b)|[.;:!?\n]|$)",
    ]
    .map(pattern)
    .into()
});
static PART: LazyLock<Regex> = LazyLock::new(|| {
    pattern(r"[|:()\[\]–—]| - |, |(?i:\b(?:for|in|as|at|to|with|from|the|our|your)\b)")
});

/// Whether the sender alone says that an employer in `tracked` wrote the mail.
pub fn is_from_employer(headers: &Headers, tracked: &[Tracked]) -> bool {
    let subject = tokens(&headers.subject);
    tracked
        .iter()
        .any(|job| employer(headers, &subject, &[], job, &company_key(&job.company)).is_some())
}

/// Ties `mail` to the applications in `tracked`.
pub fn place(mail: &Mail, tracked: &[Tracked]) -> Placed {
    let subject = tokens(&mail.headers.subject);
    let text = tokens(&mail.text);
    let boards: Vec<(&Url, Option<String>)> = mail
        .links
        .iter()
        .map(|link| (link, Board::find(link.as_str()).ok().map(|board| board.url)))
        .collect();
    let roles = roles(&mail.headers.subject, &mail.text);
    let named = |rule: &mut dyn FnMut(&Tracked, &[String]) -> Option<Rule>| {
        let known = tracked.iter().filter_map(|job| {
            let company = company_key(&job.company);
            let rule = rule(job, &company)?;
            Some(Known {
                title: title(&job.title),
                job,
                company,
                rule,
            })
        });
        known.collect::<Vec<_>>()
    };
    let mut known =
        named(&mut |job, company| employer(&mail.headers, &subject, &boards, job, company));
    if known.is_empty() {
        let parts = SENTENCE
            .split(&mail.text)
            .chain([mail.headers.subject.as_str()]);
        let sentences: Vec<_> = parts.map(tokens).collect();
        known = named(&mut |job, company| {
            let is_named = sentences.iter().any(|sentence| {
                names(sentence, company, true).is_some() && is_titled(sentence, job)
            });
            is_named.then_some(Rule::Name)
        });
    }
    let longer = |one: &Known<'_>, other: &Known<'_>| {
        other.company.len() > one.company.len()
            && other
                .company
                .windows(one.company.len())
                .any(|words| words == one.company)
    };
    let is_part =
        |one: &Known<'_>| one.rule == Rule::Name && known.iter().any(|other| longer(one, other));
    let kept: Vec<bool> = known.iter().map(|one| !is_part(one)).collect();
    let mut kept = kept.into_iter();
    known.retain(|_| kept.next().unwrap_or(true));

    let is_one_employer = known
        .windows(2)
        .all(|pair| pair[0].company == pair[1].company);
    if !is_one_employer {
        return beside(&known, false);
    }
    let is_linked = |one: &Known<'_>| boards.iter().any(|(link, _)| is_posting(link, one.job));
    let opening = SENTENCE.split(&mail.text).take(OPENING);
    let opening = opening.map(|text| (tokens(text), self::roles("", text)));
    let first = (subject, self::roles(&mail.headers.subject, ""));
    for (words, roles) in iter::once(first).chain(opening) {
        let is_named = |one: &Known<'_>| {
            roles.iter().any(|role| fit(role, one) == Fit::Same) || is_titled(&words, one.job)
        };
        if known.iter().any(is_named) {
            known.retain(is_named);
            if known.iter().any(is_linked) {
                known.retain(is_linked);
            }
            return beside(&known, known.len() == 1);
        }
    }
    known.retain(|one| !roles.iter().any(|role| fit(role, one) == Fit::Other));
    let is_exact = |one: &&Known<'_>| {
        is_linked(one)
            || roles.iter().any(|role| fit(role, one) == Fit::Same)
            || is_titled(&text, one.job)
    };
    let exact: Vec<usize> = (0..known.len())
        .filter(|at| is_exact(&&known[*at]))
        .collect();
    match (exact[..].len(), known.len()) {
        (0, count) => beside(&known, count == 1),
        (count, _) => {
            let mut at = 0..;
            known.retain(|_| at.next().is_some_and(|at| exact.contains(&at)));
            beside(&known, count == 1)
        }
    }
}

fn beside(known: &[Known<'_>], is_sure: bool) -> Placed {
    Placed {
        beside: known
            .iter()
            .map(|one| (one.job.id.clone(), one.rule))
            .collect(),
        is_sure,
    }
}

/// How the mail says that this employer sent it.
fn employer(
    headers: &Headers,
    subject: &[Token<'_>],
    boards: &[(&Url, Option<String>)],
    job: &Tracked,
    company: &[String],
) -> Option<Rule> {
    let board = job
        .url
        .as_deref()
        .and_then(|url| Board::find(url).ok())
        .map(|board| board.url);
    let is_same_board = |found: &Option<String>| found.is_some() && *found == board;
    let own = own_domain(job);
    let is_own = |host: &str| own.as_deref().is_some_and(|own| is_under(host, own));
    let sent_by = (headers.sender.clone(), headers.sender_name.clone());
    if boards
        .iter()
        .any(|(link, found)| is_same_board(found) || link.host_str().is_some_and(is_own))
    {
        Some(Rule::Link)
    } else if is_own(headers.domain()) || is_tenant(headers, board.as_deref()) {
        Some(Rule::Domain)
    } else if job.senders.contains(&sent_by) {
        Some(Rule::Sender)
    } else if signs_as(&headers.sender_name, company)
        || (headers.is_from_hiring() && names(subject, company, true).is_some())
    {
        Some(Rule::Name)
    } else {
        None
    }
}

/// The employer's own web domain, when the posting is on it.
fn own_domain(job: &Tracked) -> Option<String> {
    let url = Url::parse(job.url.as_deref()?).ok()?;
    let host = url.host_str()?.to_owned();
    if is_shared(&host) || Board::find(url.as_str()).is_ok() {
        return None;
    }
    let parts = [
        "www", "careers", "career", "jobs", "job", "apply", "hiring", "talent", "work", "join",
    ];
    let bare = host
        .split_once('.')
        .filter(|(first, rest)| parts.contains(first) && rest.contains('.'));
    Some(bare.map_or(host.as_str(), |(_, rest)| rest).to_owned())
}

/// Whether Workday sent it for the employer of `board`: `acme@myworkday.com` writes for
/// `acme.wd5.myworkdayjobs.com`.
fn is_tenant(headers: &Headers, board: Option<&str>) -> bool {
    let host = board.and_then(|board| Url::parse(board).ok());
    let host = host.as_ref().and_then(Url::host_str).unwrap_or_default();
    let tenant = host
        .strip_suffix(".myworkdayjobs.com")
        .and_then(|rest| rest.split('.').next());
    let sender = headers.sender.split('@').next();
    is_under(headers.domain(), "myworkday.com") && tenant.is_some() && tenant == sender
}

/// Whether a link leads to the posting of `job`.
fn is_posting(link: &Url, job: &Tracked) -> bool {
    let Some(posting) = job.url.as_deref() else {
        return false;
    };
    canonical_url(link.as_str()).is_ok_and(|link| link == posting)
        || posting_id(posting).is_some_and(|id| Some(id) == posting_id(link.as_str()))
}

/// The board of a posting and the part of its link that names it, since 1 posting has a link on each
/// host of its board.
fn posting_id(url: &str) -> Option<(String, String)> {
    let board = Board::find(url).ok()?.url;
    let url = Url::parse(url).ok()?;
    let mut parts = url.path_segments()?;
    let id = parts
        .rfind(|part| part.len() > 4 && part.contains(|letter: char| letter.is_ascii_digit()))?;
    Some((board, id.to_owned()))
}

fn title(text: &str) -> Vec<String> {
    let words = tokens(text).into_iter().map(|token| token.folded);
    words
        .filter(|word| !ASIDE.contains(&word.as_str()))
        .collect()
}

fn is_titled(text: &[Token<'_>], job: &Tracked) -> bool {
    let title: Vec<String> = tokens(&job.title)
        .into_iter()
        .map(|token| token.folded)
        .collect();
    is_title_in(text, &title)
}

/// Every role that a mail names, by the words of its title.
fn roles(subject: &str, text: &str) -> Vec<Vec<String>> {
    let text = text.replace("\n\n", ". ").replace('\n', " ");
    let mut found: Vec<String> = Vec::new();
    for role in ROLE.iter() {
        let parts = role.captures_iter(subject).chain(role.captures_iter(&text));
        found.extend(parts.map(|part| part[1].to_owned()));
    }
    found.extend(PART.split(subject).map(str::to_owned));
    let last = |part: &String| PART.split(part).last().map(title).unwrap_or_default();
    let has = |words: &[String], of: &[&str]| words.iter().any(|word| of.contains(&word.as_str()));
    let is_role = |words: &Vec<String>| has(words, ROLES) && !has(words, STAFF);
    found.iter().map(last).filter(is_role).collect()
}

fn fit(role: &[String], known: &Known<'_>) -> Fit {
    let place = title(&known.job.location);
    let is_aside = |word: &&String| {
        place.contains(word)
            || known.company.contains(word)
            || word.contains(|letter: char| letter.is_ascii_digit())
    };
    let own = &known.title;
    let role: Vec<&String> = role
        .iter()
        .filter(|word| own.contains(word) || !is_aside(word))
        .collect();
    let is_level = |word: &str| LEVELS.contains(&word);
    let same_levels = own
        .iter()
        .filter(|word| is_level(word))
        .all(|word| role.contains(&word));
    if !role.iter().all(|word| own.contains(word)) {
        Fit::Other
    } else if own
        .iter()
        .all(|word| role.contains(&word) || is_aside(&word))
    {
        Fit::Same
    } else if same_levels {
        Fit::Shorter
    } else {
        Fit::Other
    }
}
