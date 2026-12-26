//! Who sends mail about job applications, and which of those senders write for many employers.

/// The domains of the systems that employers use to answer applicants.
const HIRING: &[&str] = &[
    "applytojob.com",
    "ashbyhq.com",
    "avature.net",
    "bamboohr.com",
    "breezy-mail.com",
    "breezy.hr",
    "codesignal.com",
    "codility.com",
    "comeet-notifications.com",
    "eightfold.ai",
    "goodtime.io",
    "greenhouse-mail.io",
    "greenhouse.io",
    "hackerrank.com",
    "hackerrankforwork.com",
    "hire.lever.co",
    "icims.com",
    "jazz.co",
    "jobvite.com",
    "lever.co",
    "myworkday.com",
    "myworkdayjobs.com",
    "oraclecloud.com",
    "personio.com",
    "personio.de",
    "pinpointhq.com",
    "recruitee.com",
    "recruiterbox.com",
    "rippling.com",
    "smartrecruiters.com",
    "successfactors.com",
    "successfactors.eu",
    "taleo.net",
    "teamtailor-mail.com",
    "teamtailor.com",
    "testgorilla.com",
    "ultipro.com",
    "workable.com",
    "workablemail.com",
    "workday.com",
];

/// More hosts that hold the pages of many employers, so the host of a link there names none.
const SHARED: &[&str] = &[
    "bit.ly",
    "facebook.com",
    "github.com",
    "glassdoor.com",
    "gmail.com",
    "google.com",
    "icloud.com",
    "indeed.com",
    "instagram.com",
    "linkedin.com",
    "naukri.com",
    "notion.site",
    "outlook.com",
    "seek.com.au",
    "stepstone.de",
    "wellfound.com",
    "x.com",
    "xing.com",
    "ycombinator.com",
    "yahoo.com",
    "youtube.com",
    "ziprecruiter.com",
];

/// Whether `host` is a system that employers answer applicants with.
pub fn is_hiring(host: &str) -> bool {
    is_in(HIRING, host)
}

/// Whether `host` serves many employers or many people.
pub(crate) fn is_shared(host: &str) -> bool {
    is_in(HIRING, host) || is_in(SHARED, host)
}

fn is_in(domains: &[&str], host: &str) -> bool {
    domains.iter().any(|domain| is_under(host, domain))
}

/// Whether `host` is `domain` or a part of it.
pub(crate) fn is_under(host: &str, domain: &str) -> bool {
    host.strip_suffix(domain)
        .is_some_and(|rest| rest.is_empty() || rest.ends_with('.'))
}
