//! 1 mailbox at Microsoft over Microsoft Graph, under the scope `Mail.Read`, which lets the app change
//! nothing. The app sends only `GET`.

use std::time::Duration;

use futures_util::{StreamExt, TryStreamExt, stream};
use mail_parser::DateTime;
use serde::Deserialize;
use serde::de::{DeserializeOwned, IgnoredAny};
use url::Url;

use crate::api::{Api, unreadable};
use crate::mailbox::{Failure, Folder, Holds, Listed, Part};
use crate::message::{Headers, Mail};
use crate::trust::Trust;

/// Microsoft's names for the folders with mail that the candidate wrote or threw away
/// (<https://learn.microsoft.com/en-us/graph/api/resources/mailfolder>).
const OWN: [&str; 4] = ["deleteditems", "drafts", "outbox", "sentitems"];
const JUNK: &str = "junkemail";
/// A mailbox takes 4 questions side by side
/// (<https://learn.microsoft.com/en-us/graph/throttling-limits#outlook-service-limits>).
const SIDE_BY_SIDE: usize = 4;
/// How many mails 1 part holds.
const AT_ONCE: &str = "odata.maxpagesize=100";
/// All that the app asks of a mail before it wants the text. `bodyPreview` is a part of the text, so it is
/// not here.
const HEAD: &str = "receivedDateTime,from,subject,internetMessageId,parentFolderId";

#[derive(Deserialize)]
struct Page<T> {
    value: Vec<T>,
    #[serde(rename = "@odata.nextLink")]
    next: Option<String>,
    #[serde(rename = "@odata.deltaLink")]
    delta: Option<String>,
}

#[derive(Deserialize)]
struct Known {
    id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Directory {
    id: String,
    display_name: String,
    child_folder_count: u32,
    #[serde(rename = "@odata.type")]
    kind: Option<String>,
}

/// A mail that came or changed, or 1 that left the folder. Of a change, Microsoft may name only what
/// changed.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Message {
    id: String,
    received_date_time: Option<String>,
    from: Option<Sender>,
    subject: Option<String>,
    internet_message_id: Option<String>,
    parent_folder_id: Option<String>,
    #[serde(rename = "@removed")]
    removed: Option<IgnoredAny>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Sender {
    #[serde(default)]
    email_address: Address,
}

#[derive(Default, Deserialize)]
struct Address {
    name: Option<String>,
    address: Option<String>,
}

/// Where 1 mail is, and nothing else of it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Placed {
    parent_folder_id: String,
}

struct Place {
    id: String,
    folder: Folder,
}

/// A mailbox that the app signed in to.
pub struct Mailbox {
    api: Api,
    at: Url,
    places: Option<Vec<Place>>,
}

fn gone() -> Failure {
    unreadable("the mailbox does not answer")
}

impl Mailbox {
    pub fn new(trust: &Trust, at: Url, token: String) -> Result<Self, Failure> {
        Ok(Self {
            api: Api::new(trust, token)?,
            at,
            places: None,
        })
    }

    /// The address of a path. `query` stands in it as it is, because Microsoft names its words with a `$`.
    fn url(&self, path: &[&str], query: Option<&str>) -> Result<Url, Failure> {
        let mut url = self.at.clone();
        let parts = url.path_segments_mut();
        let mut parts = parts.map_err(|()| unreadable("its address takes no path"))?;
        parts.pop_if_empty().extend(path);
        drop(parts);
        url.set_query(query);
        Ok(url)
    }

    async fn get<T: DeserializeOwned>(
        &self,
        path: &[&str],
        query: &str,
    ) -> Result<Option<T>, Failure> {
        self.api.get(self.url(path, Some(query))?).await
    }

    /// Looks for the inbox. A Microsoft account that somebody made with an address of another provider has
    /// none, and it signs in like any other.
    pub async fn has_inbox(&self) -> Result<(), Failure> {
        match self.get(&["mailFolders", "inbox"], "$select=id").await {
            Ok(Some(Known { .. })) => Ok(()),
            Ok(None) | Err(Failure::Refused) => Err(Failure::NoInbox),
            Err(failure) => Err(failure),
        }
    }

    async fn known(&self, name: &str) -> Result<Option<String>, Failure> {
        let known = self.get(&["mailFolders", name], "$select=id").await?;
        Ok(known.map(|Known { id }| id))
    }

    /// Every folder by its name, such as `Inbox/Jobs`. The app looks into no folder of `OWN`, and leaves out
    /// each search folder, because it shows mail that other folders hold.
    async fn places(&mut self) -> Result<&[Place], Failure> {
        let places = match self.places.take() {
            Some(places) => places,
            None => self.every_place().await?,
        };
        Ok(self.places.insert(places))
    }

    async fn every_place(&self) -> Result<Vec<Place>, Failure> {
        let own = stream::iter(OWN.map(|name| self.known(name)));
        let own: Vec<_> = own.buffered(SIDE_BY_SIDE).try_collect().await?;
        let junk = self.known(JUNK).await?;
        let holds = |id: &str| match id {
            id if own.iter().flatten().any(|own| own == id) => Holds::Own,
            id if junk.as_deref() == Some(id) => Holds::Junk,
            _ => Holds::Mail,
        };
        let query = "$select=id,displayName,childFolderCount&$top=100";
        let mut lists = vec![(String::new(), self.url(&["mailFolders"], Some(query))?)];
        let mut places = Vec::new();
        while let Some((above, list)) = lists.pop() {
            let page: Page<Directory> = self.api.get(list).await?.ok_or_else(gone)?;
            if let Some(next) = page.next {
                lists.push((above.clone(), self.own_address(&next)?));
            }
            let is_search = |folder: &Directory| {
                let kind = folder.kind.as_deref().unwrap_or_default();
                kind.ends_with("mailSearchFolder")
            };
            for folder in page.value.into_iter().filter(|one| !is_search(one)) {
                let holds = holds(&folder.id);
                let name = above.clone() + &folder.display_name.replace('/', "\u{2215}");
                if folder.child_folder_count > 0 && holds != Holds::Own {
                    let path = ["mailFolders", &folder.id, "childFolders"];
                    lists.push((format!("{name}/"), self.url(&path, Some(query))?));
                }
                places.push(Place {
                    id: folder.id,
                    folder: Folder { name, holds },
                });
            }
        }
        places.sort_by(|a, b| a.folder.name.cmp(&b.folder.name));
        Ok(places)
    }

    pub async fn folders(&mut self) -> Result<Vec<Folder>, Failure> {
        let places = self.places().await?.iter();
        Ok(places.map(|place| place.folder.clone()).collect())
    }

    /// The id of the folder with this name.
    async fn place(&mut self, name: &str) -> Result<Option<String>, Failure> {
        let mut places = self.places().await?.iter();
        let place = places.find(|place| place.folder.name == name);
        Ok(place.map(|place| place.id.clone()))
    }

    /// An address that Microsoft gave, if it is at the same server. The app sends its token there.
    fn own_address(&self, address: &str) -> Result<Url, Failure> {
        let url = Url::parse(address).ok();
        let url = url.filter(|url| url.origin() == self.at.origin());
        url.ok_or_else(|| unreadable("it sends the app to another server"))
    }

    /// The mail of a folder after `from`, the oldest of each part first. With no `from`, or one that
    /// Microsoft forgot, that which came since `since`, in milliseconds since 1970, UTC.
    ///
    /// A cursor is the id of the folder and the address that Microsoft gave for the next question. The id
    /// says whether the name still stands for the folder that the app read.
    pub async fn newer(
        &mut self,
        folder: &str,
        from: Option<&str>,
        since: i64,
    ) -> Result<Part, Failure> {
        let place = self.place(folder).await?;
        let place = place.ok_or_else(|| unreadable("the mailbox has no such folder"))?;
        let from = from.and_then(|from| from.split_once(' '));
        if let Some((_, from)) = from.filter(|(id, _)| *id == place)
            && let Some(page) = self.changes(self.own_address(from)?).await?
        {
            return part(&place, page);
        }
        let since = DateTime::from_timestamp(since.div_euclid(1_000)).to_rfc3339();
        let query = format!("$select={HEAD}&$filter=receivedDateTime+ge+{since}");
        let path = ["mailFolders", &place, "messages", "delta"];
        let first = self.changes(self.url(&path, Some(&query))?).await?;
        part(&place, first.ok_or_else(gone)?)
    }

    async fn changes(&self, at: Url) -> Result<Option<Page<Message>>, Failure> {
        self.api.get_preferring(at, AT_ONCE).await
    }

    /// 1 whole mail, or `None` when this folder does not hold it now. Microsoft finds a mail by its id
    /// wherever it is, so the app asks for its folder first.
    pub async fn mail(&mut self, folder: &str, id: &str) -> Result<Option<Mail>, Failure> {
        let Some(place) = self.place(folder).await? else {
            return Ok(None);
        };
        let mail = ["messages", id];
        let now: Option<Placed> = self.get(&mail, "$select=parentFolderId").await?;
        if now.is_none_or(|now| now.parent_folder_id != place) {
            return Ok(None);
        }
        let whole = self.url(&["messages", id, "$value"], None)?;
        let whole = self.api.bytes(whole).await?;
        Ok(whole.map(|whole| Mail::read(&whole)))
    }
}

/// The mail of 1 answer about a folder.
fn part(place: &str, page: Page<Message>) -> Result<Part, Failure> {
    let came = page.value.into_iter().filter(|mail| mail.removed.is_none());
    let listed = came.filter_map(|mail| listed(place, mail).transpose());
    let mut listed: Vec<_> = listed.collect::<Result<_, _>>()?;
    listed.sort_by_key(|mail| mail.received_at);
    let cursor = |address: String| format!("{place} {address}");
    let next = page.next.map(cursor);
    let last = page.delta.map(cursor);
    let on = next.clone().or(last);
    Ok(Part {
        listed,
        cursor: Some(on.ok_or_else(|| unreadable("it names no place for the next question"))?),
        next,
        rest: Duration::ZERO,
    })
}

/// The headers of a mail, or `None` for a change that names no date. The app has that mail already.
fn listed(place: &str, mail: Message) -> Result<Option<Listed>, Failure> {
    let (Some(at), Some(folder)) = (mail.received_date_time, mail.parent_folder_id) else {
        return Ok(None);
    };
    if folder != place {
        return Err(unreadable("it lists a mail that is in another folder"));
    }
    let at = DateTime::parse_rfc3339(&at).ok_or_else(|| unreadable("a mail has no such date"))?;
    let text = |text: Option<String>| text.unwrap_or_default().trim().to_owned();
    let Address { name, address } = mail.from.unwrap_or_default().email_address;
    let message_id = text(mail.internet_message_id);
    let message_id = message_id.trim_start_matches('<').trim_end_matches('>');
    Ok(Some(Listed {
        id: mail.id,
        received_at: at.to_timestamp() * 1_000,
        headers: Headers {
            message_id: (!message_id.is_empty()).then(|| message_id.to_owned()),
            sender: text(address).to_lowercase(),
            sender_name: text(name),
            subject: text(mail.subject),
        },
    }))
}
