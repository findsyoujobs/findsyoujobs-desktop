use findsyoujobs_people::{Broke, Fault};
use std::sync::LazyLock;

use regex::Regex;
use url::Url;

const SIGN_IN: [&str; 6] = [
    "/authwall",
    "/checkpoint/lg",
    "/checkpoint/rm",
    "/login",
    "/signup",
    "/uas/",
];

static CHECK: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"security (check|verification)|verify (it's|its|it is) you|captcha"));
static LIMITED: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r"unusual activity|(account|access|invitations?|you).{0,40}\brestricted\b|\brestricted\b.{0,40}(account|invitations?)",
    )
});
static NO_MORE: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(reached|hit|exceeded).{0,60}\blimit\b|too many (pending )?invit"));
pub(crate) static WARNINGS: LazyLock<String> = LazyLock::new(|| {
    let rules = [&CHECK, &LIMITED, &NO_MORE].map(|rule| rule.as_str().replacen("(?i)", "", 1));
    rules.join("|")
});
static FINAL: LazyLock<Regex> = LazyLock::new(|| pattern(r"permanent"));
static SPAN: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"\b(\d{1,3}|an?|one|two|three)[ -](hour|day|week|month)s?\b"));

#[expect(
    clippy::unwrap_used,
    reason = "a test compiles every rule of this file"
)]
fn pattern(text: &str) -> Regex {
    Regex::new(&format!("(?i){text}")).unwrap()
}

fn named_ms(text: &str) -> Option<u64> {
    const HOUR_MS: u64 = 60 * 60 * 1_000;
    let spans = SPAN.captures_iter(text).filter_map(|span| {
        let count = match span.get(1)?.as_str().to_lowercase().as_str() {
            "a" | "an" | "one" => 1,
            "two" => 2,
            "three" => 3,
            digits => digits.parse().ok()?,
        };
        let unit = match span.get(2)?.as_str().to_lowercase().as_str() {
            "hour" => HOUR_MS,
            "day" => 24 * HOUR_MS,
            "week" => 7 * 24 * HOUR_MS,
            _ => 31 * 24 * HOUR_MS,
        };
        Some(count * unit)
    });
    spans.max()
}

pub(crate) fn of_address(address: &str) -> Option<Fault> {
    let url = Url::parse(address).ok()?;
    let path = url.path();
    if SIGN_IN.iter().any(|start| path.starts_with(start)) {
        return Some(Fault::SignedOut);
    }
    path.starts_with("/checkpoint").then_some(Fault::Checkpoint)
}

pub(crate) fn of_warning(text: &str) -> Option<Fault> {
    if CHECK.is_match(text) {
        return Some(Fault::Checkpoint);
    }
    if NO_MORE.is_match(text) {
        return Some(Fault::LimitReached {
            for_ms: named_ms(text),
        });
    }
    LIMITED.is_match(text).then(|| Fault::Restricted {
        for_ms: named_ms(text),
        is_final: FINAL.is_match(text),
    })
}

pub(crate) fn of_broke(broke: Broke) -> Fault {
    match broke {
        Broke::Status { status: 429 | 999 } => Fault::Throttled,
        Broke::Status { status: 401 } => Fault::SignedOut,
        Broke::Status { status: 403 | 404 } => Fault::PersonGone,
        Broke::Status { status } => Fault::Transient {
            detail: format!("the site answered {status}"),
        },
        Broke::NoTarget { detail } => Fault::PageChanged { wanted: detail },
        Broke::HeldBack { detail } => Fault::WrongChat { wanted: detail },
        Broke::TimedOut { detail } => Fault::TimedOut { wanted: detail },
        Broke::Lost { detail } => Fault::Transient { detail },
        Broke::Refused { detail } => Fault::Refused { detail },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY_MS: u64 = 24 * 60 * 60 * 1_000;

    #[test]
    fn every_rule_compiles() {
        for rule in [&CHECK, &LIMITED, &NO_MORE, &FINAL, &SPAN] {
            assert!(!rule.as_str().is_empty());
        }
    }

    #[test]
    fn an_address_tells_a_sign_in_page_from_a_check_of_identity() {
        let cases = [
            (
                "https://www.linkedin.com/authwall?trk=x",
                Some(Fault::SignedOut),
            ),
            (
                "https://www.linkedin.com/uas/login?session_redirect=x",
                Some(Fault::SignedOut),
            ),
            (
                "https://www.linkedin.com/checkpoint/lg/login-submit",
                Some(Fault::SignedOut),
            ),
            (
                "https://www.linkedin.com/checkpoint/challenge/AgE",
                Some(Fault::Checkpoint),
            ),
            ("https://www.linkedin.com/feed/", None),
            ("https://www.linkedin.com/in/login-smith/", None),
        ];
        for (address, fault) in cases {
            assert_eq!(of_address(address), fault, "{address}");
        }
    }

    #[test]
    fn a_warning_names_its_kind_and_its_time() {
        let cases = [
            (
                "You've reached the weekly invitation limit",
                Some(Fault::LimitReached { for_ms: None }),
            ),
            (
                "We noticed unusual activity on your account. Try again in 24 hours.",
                Some(Fault::Restricted {
                    for_ms: Some(DAY_MS),
                    is_final: false,
                }),
            ),
            (
                "Your account is restricted from sending invitations for one week",
                Some(Fault::Restricted {
                    for_ms: Some(7 * DAY_MS),
                    is_final: false,
                }),
            ),
            (
                "Your account has been permanently restricted",
                Some(Fault::Restricted {
                    for_ms: None,
                    is_final: true,
                }),
            ),
            ("Let's do a quick security check", Some(Fault::Checkpoint)),
            ("Add a note to your invitation?", None),
        ];
        for (text, fault) in cases {
            assert_eq!(of_warning(text), fault, "{text}");
        }
    }

    #[test]
    fn a_status_pauses_the_account_only_when_the_site_means_it() {
        let status = |status| of_broke(Broke::Status { status });
        assert_eq!(status(429), Fault::Throttled);
        assert_eq!(status(999), Fault::Throttled);
        assert_eq!(status(401), Fault::SignedOut);
        assert_eq!(status(404), Fault::PersonGone);
        assert!(matches!(status(503), Fault::Transient { .. }));
    }
}
