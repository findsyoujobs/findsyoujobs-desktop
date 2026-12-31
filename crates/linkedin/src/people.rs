use findsyoujobs_people::{Card, Company, Fault, Found, Meter};
use serde::de::DeserializeOwned;
use url::form_urlencoded;

use crate::link::{Link, changed};

const PULLS: u32 = 4;

fn address(page: &str, facts: &[(&str, &str)]) -> String {
    let mut query = form_urlencoded::Serializer::new(String::new());
    query.extend_pairs(facts.iter().filter(|(_, value)| !value.is_empty()));
    format!("{page}?{}", query.finish())
}

/// The people on 1 page of the search among those who work at the company now, by the first role that finds
/// somebody. The company's own page links to that search. No profile is opened.
pub(crate) async fn at_company(
    link: &mut Link,
    origin: &str,
    company: &str,
    roles: &[String],
    page: u32,
) -> Result<Found, Fault> {
    link.open(&format!("{origin}/company/{company}/")).await?;
    let staff: Option<String> = link.see("staff", &[]).await?;
    let staff = staff.ok_or_else(|| changed("the people of the company"))?;
    let page = if page > 1 {
        page.to_string()
    } else {
        String::new()
    };
    let mut people = Vec::new();
    for role in roles {
        let search = address(
            &format!("{origin}/search/results/people/"),
            &[
                ("currentCompany", &staff),
                ("origin", "FACETED_SEARCH"),
                ("keywords", role),
                ("page", &page),
            ],
        );
        link.look().await?;
        link.spend(Meter::Searches).await?;
        link.open(&search).await?;
        link.wait_for("ofCompany").await?;
        people = cards(link).await?;
        if !people.is_empty() {
            break;
        }
    }
    Ok(Found::People { people })
}

async fn cards(link: &mut Link) -> Result<Vec<Card>, Fault> {
    if !lists_any(link).await? {
        return Ok(vec![]);
    }
    scroll_through(link).await?;
    let people: Vec<Card> = read_all(link, "cards").await?;
    if people.iter().all(|card| card.headline.is_empty()) {
        return Err(changed("a headline"));
    }
    Ok(people)
}

/// The companies that the site lists for a name.
pub(crate) async fn companies(link: &mut Link, page: &str, name: &str) -> Result<Found, Fault> {
    let search = address(
        page,
        &[("keywords", name), ("origin", "GLOBAL_SEARCH_HEADER")],
    );
    link.spend(Meter::Searches).await?;
    link.open(&search).await?;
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
