use url::form_urlencoded;

use crate::link::Link;
use crate::message::{Card, Company, Fault, Found};
use crate::pacing::Meter;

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
    link.wait_for("results").await?;
    scroll_through(link).await?;
    let company = letters(search.company);
    let mut people: Vec<Card> = link.read("cards", &[]).await?;
    people.retain(|card| letters(&card.headline).contains(&company));
    Ok(Found::People { people })
}

/// The companies that the site lists for a name.
pub(crate) async fn companies(link: &mut Link, page: &str, name: &str) -> Result<Found, Fault> {
    link.spend(Meter::Searches).await?;
    link.open(&address(page, name, 1)).await?;
    link.wait_for("results").await?;
    let companies: Vec<Company> = link.read("companies", &[]).await?;
    Ok(Found::Companies { companies })
}

async fn scroll_through(link: &mut Link) -> Result<(), Fault> {
    for _ in 0..PULLS {
        link.look().await?;
        link.scroll(600).await?;
    }
    Ok(())
}
