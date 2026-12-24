use url::{Url, form_urlencoded};

use crate::http::{SourceError, web_address};

const TRACKING: &[&str] = &[
    "ref",
    "referer",
    "referrer",
    "src",
    "source",
    "medium",
    "campaign",
    "gh_src",
    "lever-origin",
    "lever-source",
    "lever-source[]",
    "fbclid",
    "gclid",
    "msclkid",
    "mc_cid",
    "mc_eid",
];

const SMARTRECRUITERS: &[&str] = &["jobs.smartrecruiters.com", "careers.smartrecruiters.com"];

/// The 1 form of a job's link, which the store keys the job by.
///
/// It keeps `www.` and every query parameter that isn't tracking, because `gh_jid` alone tells 2 jobs apart.
pub fn canonical_url(raw: &str) -> Result<String, SourceError> {
    let mut url = web_address(raw)?;
    url.set_fragment(None);
    let host = url.host_str().unwrap_or_default();
    let named = host.trim_end_matches('.').to_string();
    if named != host {
        url.set_host(Some(&named))
            .map_err(|broken| SourceError::BadUrl {
                url: raw.to_string(),
                reason: broken.to_string(),
            })?;
    }
    let path = url.path().trim_end_matches('/').to_string();
    if let Some(job) = smartrecruiters_job(&url, &path) {
        return Ok(job);
    }
    url.set_path(&path);
    let mut kept: Vec<&str> = url
        .query()
        .unwrap_or_default()
        .split('&')
        .filter(|pair| identifies(pair))
        .collect();
    kept.sort_unstable();
    let query = kept.join("&");
    url.set_query(Some(query.as_str()).filter(|query| !query.is_empty()));
    Ok(url.into())
}

fn smartrecruiters_job(url: &Url, path: &str) -> Option<String> {
    if !SMARTRECRUITERS.contains(&url.host_str()?) {
        return None;
    }
    let parts: Vec<&str> = path.split('/').collect();
    let (company, job) = match parts[..] {
        ["", company, "postings", job] | ["", company, job] => (company, job),
        _ => return None,
    };
    let id = job
        .split('-')
        .next()
        .filter(|id| !id.is_empty() && id.bytes().all(|digit| digit.is_ascii_digit()))?;
    Some(format!("https://jobs.smartrecruiters.com/{company}/{id}"))
}

fn identifies(pair: &str) -> bool {
    form_urlencoded::parse(pair.as_bytes()).any(|(name, _)| {
        let name = name.to_lowercase();
        !name.starts_with("utm_") && !TRACKING.contains(&name.as_str())
    })
}
