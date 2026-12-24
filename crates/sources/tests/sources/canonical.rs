use findsyoujobs_sources::canonical::canonical_url;
use findsyoujobs_sources::http::SourceError;

use crate::Checked;

#[test]
fn the_same_job_link_in_different_forms_gives_1_key() -> Checked {
    for (raw, key) in [
        (
            "HTTPS://Jobs.Lever.CO/Acme/1",
            "https://jobs.lever.co/Acme/1",
        ),
        (
            " https://jobs.lever.co/acme/1 \n",
            "https://jobs.lever.co/acme/1",
        ),
        (
            "https://jobs.lever.co:443/acme/1/",
            "https://jobs.lever.co/acme/1",
        ),
        (
            "http://careers.example:80/1#apply",
            "http://careers.example/1",
        ),
        (
            "https://careers.example:8443/1",
            "https://careers.example:8443/1",
        ),
        ("https://careers.example", "https://careers.example/"),
        (
            "https://careers.example./jobs",
            "https://careers.example/jobs",
        ),
        (
            "https://careers.example../jobs",
            "https://careers.example/jobs",
        ),
        (
            "https://careers.example/jobs//",
            "https://careers.example/jobs",
        ),
        (
            "https://www.careers.example/1",
            "https://www.careers.example/1",
        ),
        (
            "https://careers.example/jobs?gh_jid=42&utm_source=linkedin&UTM_Campaign=x&gh_src=abc",
            "https://careers.example/jobs?gh_jid=42",
        ),
        (
            "https://careers.example/1?ref=x&referer=x&referrer=x&src=x&source=x&medium=x&campaign=x",
            "https://careers.example/1",
        ),
        (
            "https://careers.example/1?fbclid=x&gclid=x&msclkid=x&mc_cid=x&mc_eid=x",
            "https://careers.example/1",
        ),
        (
            "https://jobs.lever.co/acme/1?lever-origin=applied&lever-source=X&lever-source%5B%5D=Y",
            "https://jobs.lever.co/acme/1",
        ),
        (
            "https://careers.example/1?b=2&a=1&b=1",
            "https://careers.example/1?a=1&b=1&b=2",
        ),
        (
            "https://careers.example/1?q=c%2B%2B%26go&empty=",
            "https://careers.example/1?empty=&q=c%2B%2B%26go",
        ),
        ("https://careers.example/1?", "https://careers.example/1"),
        (
            "https://careers.example/1?reference=7&sources=2",
            "https://careers.example/1?reference=7&sources=2",
        ),
        (
            "https://bücher.example/stelle/entwickler",
            "https://xn--bcher-kva.example/stelle/entwickler",
        ),
    ] {
        assert_eq!(canonical_url(raw)?, key, "{raw}");
        assert_eq!(canonical_url(key)?, key, "{key} again");
    }
    Ok(())
}

#[test]
fn every_form_of_a_smartrecruiters_link_gives_the_link_that_opens() -> Checked {
    let job = "https://jobs.smartrecruiters.com/Freshworks/744000163333090";
    for raw in [
        job,
        "https://jobs.smartrecruiters.com/Freshworks/744000163333090-gtm-ai-engineer?oga=true",
        "https://jobs.smartrecruiters.com/Freshworks/postings/744000163333090",
        "http://careers.smartrecruiters.com/Freshworks/744000163333090/",
    ] {
        assert_eq!(canonical_url(raw)?, job, "{raw}");
    }
    for page in [
        "https://jobs.smartrecruiters.com/Freshworks",
        "https://jobs.smartrecruiters.com/Freshworks/about-us",
        "https://jobs.smartrecruiters.com/Freshworks/744000163333090/apply",
        "https://careers.example/Freshworks/744000163333090-gtm-ai-engineer",
    ] {
        assert_eq!(canonical_url(page)?, page);
    }
    Ok(())
}

#[test]
fn text_that_is_not_a_web_link_is_refused() {
    for raw in [
        "",
        "   ",
        "careers.example/1",
        "mailto:jobs@example.com",
        "javascript:alert(1)",
        "ftp://a.example/1",
        "https://",
        "https://user:secret@careers.example/1",
        "https://user@careers.example/1",
        "https://:secret@careers.example/1",
        "https://./1",
    ] {
        let refused = canonical_url(raw);
        assert!(
            matches!(&refused, Err(SourceError::BadUrl { .. })),
            "{raw}: {refused:?}"
        );
    }
}

#[test]
fn a_key_made_again_from_a_key_never_changes() -> Checked {
    let pieces = [
        "https://",
        "HTTP://",
        "Jobs.smartrecruiters.com",
        "a.example",
        ":443",
        ":8080",
        "/",
        "//",
        "/acme",
        "/12345",
        "/postings",
        "-Slug",
        "?",
        "&",
        "=",
        "utm_x=1",
        "gh_jid=4",
        "ref",
        "%2F",
        "%",
        "+",
        " ",
        "ü",
        "#x",
        "..",
        ";",
    ];
    let mut random = fastrand::Rng::with_seed(5);
    let mut keyed = 0;
    for _ in 0..20_000 {
        let start = random.usize(..2);
        let host = random.usize(2..4);
        let tail: String = (0..random.usize(..8))
            .map(|_| pieces[random.usize(4..pieces.len())])
            .collect();
        let raw = format!("{}{}{tail}", pieces[start], pieces[host]);
        if let Ok(key) = canonical_url(&raw) {
            assert_eq!(canonical_url(&key)?, key, "{raw}");
            keyed += 1;
        }
    }
    assert!(keyed > 10_000, "{keyed}");
    Ok(())
}
