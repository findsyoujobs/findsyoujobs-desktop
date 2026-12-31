use findsyoujobs_people::{Card, Company, Fault, Found, Meter};
use serde::de::DeserializeOwned;
use url::form_urlencoded;

use crate::link::{Link, changed};

const PULLS: u32 = 4;

pub(crate) struct Search<'a> {
    pub company: &'a str,
    pub role: &'a str,
    pub page: u32,
}

fn address(page: &str, words: &str, number: u32) -> String {
    let mut query = form_urlencoded::Serializer::new(String::new());
    query.append_pair("keywords", words);
    query.append_pair("origin", "GLOBAL_SEARCH_HEADER");
    if number > 1 {
        query.append_pair("page", &number.to_string());
    }
    format!("{page}?{}", query.finish())
}

fn letters(text: &str) -> String {
    let words = text.split(|character: char| !character.is_alphanumeric());
    let words: Vec<_> = words.filter(|word| !word.is_empty()).collect();
    format!(" {} ", words.join(" ").to_lowercase())
}

/// The people on 1 page of the search whose own headline names the company. No profile is opened.
pub(crate) async fn at_company(
    link: &mut Link,
    page: &str,
    search: &Search<'_>,
) -> Result<Found, Fault> {
    let words = format!("{} {}", search.role, search.company);
    link.spend(Meter::Searches).await?;
    link.open(&address(page, words.trim(), search.page)).await?;
    if !lists_any(link).await? {
        return Ok(Found::People { people: vec![] });
    }
    scroll_through(link).await?;
    let mut people: Vec<Card> = read_all(link, "cards").await?;
    if people.iter().all(|card| card.headline.is_empty()) {
        return Err(changed("a headline"));
    }
    let company = letters(search.company);
    people.retain(|card| letters(&card.headline).contains(&company));
    Ok(Found::People { people })
}

/// The companies that the site lists for a name.
pub(crate) async fn companies(link: &mut Link, page: &str, name: &str) -> Result<Found, Fault> {
    link.spend(Meter::Searches).await?;
    link.open(&address(page, name, 1)).await?;
    let companies: Vec<Company> = if lists_any(link).await? {
        read_all(link, "companies").await?
    } else {
        vec![]
    };
    Ok(Found::Companies { companies })
}

/// Whether the search lists anything. The site says it in words when it lists nothing.
async fn lists_any(link: &mut Link) -> Result<bool, Fault> {
    let listed = link.see("results", &[]).await?;
    listed.ok_or_else(|| changed("results"))
}

/// The list of a page that lists something. An empty read means that the reader no longer fits the page.
async fn read_all<T: DeserializeOwned>(link: &mut Link, name: &str) -> Result<Vec<T>, Fault> {
    let listed = link.read(name, &[]).await?;
    if listed.is_empty() {
        return Err(changed(name));
    }
    Ok(listed)
}

async fn scroll_through(link: &mut Link) -> Result<(), Fault> {
    for _ in 0..PULLS {
        link.look().await?;
        link.scroll(600).await?;
    }
    Ok(())
}
