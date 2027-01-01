//! 1 Gmail mailbox over the Gmail API, under the scope `gmail.readonly`, which lets the app change
//! nothing. The app sends only `GET`.

use std::time::Duration;

use base64::Engine;
use base64::alphabet::URL_SAFE;
use base64::engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig};
use futures_util::{StreamExt, TryStreamExt, stream};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use url::Url;

use crate::api::{Api, unreadable};
use crate::mailbox::{Failure, Folder, Holds, Listed, Part};
use crate::message::{Headers, Mail};
use crate::trust::Trust;

/// The name of the folder that stands for every mail outside Spam and Trash.
const ALL: &str = "All Mail";
/// The labels of mail that the candidate wrote or threw away, and of spam, which is a folder of its
/// own.
const NOT_IN_ALL: [&str; 4] = ["SPAM", "TRASH", "SENT", "DRAFT"];
/// How many mails 1 part holds.
const AT_ONCE: usize = 100;
/// How many questions run side by side.
const SIDE_BY_SIDE: usize = 10;
/// Headers cost 20 units a mail, and a mailbox may use 6,000 a minute
/// (<https://developers.google.com/workspace/gmail/api/guides/quotas>).
const REST: Duration = Duration::from_secs(30);
const BASE_64: GeneralPurpose = GeneralPurpose::new(
    &URL_SAFE,
    GeneralPurposeConfig::new().with_decode_padding_mode(DecodePaddingMode::Indifferent),
);

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Profile {
    email_address: String,
    history_id: String,
}

#[derive(Deserialize)]
struct Labels {
    #[serde(default)]
    labels: Vec<Label>,
}

#[derive(Clone, Deserialize)]
struct Label {
    id: String,
    name: String,
    #[serde(rename = "type")]
    kind: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Found {
    #[serde(default)]
    messages: Vec<Message>,
    next_page_token: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Changes {
    #[serde(default)]
    history: Vec<Change>,
    next_page_token: Option<String>,
    history_id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Change {
    id: String,
    #[serde(default)]
    messages_added: Vec<Added>,
    #[serde(default)]
    labels_added: Vec<Added>,
}

#[derive(Deserialize)]
struct Added {
    message: Message,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Message {
    id: String,
    #[serde(default)]
    label_ids: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Seen {
    id: String,
    #[serde(default)]
    label_ids: Vec<String>,
    internal_date: String,
    payload: Payload,
}

/// The labels of 1 mail and nothing else of it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Labelled {
    #[serde(default)]
    label_ids: Vec<String>,
}

#[derive(Deserialize)]
struct Payload {
    #[serde(default)]
    headers: Vec<Header>,
}

#[derive(Deserialize)]
struct Header {
    name: String,
    value: String,
}

/// 1 whole mail, and its labels at the moment when Gmail sent it.
#[derive(Deserialize)]
struct Whole {
    #[serde(flatten)]
    now: Labelled,
    raw: String,
}

/// A mailbox that the app signed in to.
pub struct Mailbox {
    api: Api,
    at: Url,
    labels: Option<Vec<Label>>,
}

fn gone() -> Failure {
    unreadable("the mailbox does not answer")
}

/// Whether the folder of a label holds a mail with these labels. `None` is the folder with all mail.
fn holds(label: Option<&str>, labels: &[String]) -> bool {
    let has = |label: &str| labels.iter().any(|one| one == label);
    match label {
        None => !NOT_IN_ALL.into_iter().any(has),
        Some(label) => has(label) && !has("TRASH") && (label == "SPAM" || !has("SPAM")),
    }
}

impl Mailbox {
    pub fn new(trust: &Trust, at: Url, token: String) -> Result<Self, Failure> {
        Ok(Self {
            api: Api::new(trust, token)?,
            at,
            labels: None,
        })
    }

    async fn get<T: DeserializeOwned>(
        &self,
        path: &str,
        query: &[(&str, &str)],
    ) -> Result<Option<T>, Failure> {
        let mut url = self.at.join(path).map_err(unreadable)?;
        url.query_pairs_mut().extend_pairs(query);
        self.api.get(url).await
    }

    async fn profile(&self) -> Result<Profile, Failure> {
        self.get("profile", &[]).await?.ok_or_else(gone)
    }

    /// The address of the mailbox.
    pub async fn address(&self) -> Result<String, Failure> {
        Ok(self.profile().await?.email_address)
    }

    async fn labels(&mut self) -> Result<&[Label], Failure> {
        let labels = match self.labels.take() {
            Some(labels) => labels,
            None => {
                let every: Labels = self.get("labels", &[]).await?.ok_or_else(gone)?;
                let is_shown = |label: &Label| {
                    label.kind == "user" || ["INBOX", "SPAM"].contains(&label.id.as_str())
                };
                every.labels.into_iter().filter(is_shown).collect()
            }
        };
        Ok(self.labels.insert(labels))
    }

    /// Every label that holds mail for the candidate, after the folder with all mail.
    pub async fn folders(&mut self) -> Result<Vec<Folder>, Failure> {
        let all = Folder {
            name: ALL.to_owned(),
            holds: Holds::All,
        };
        let labels = self.labels().await?.iter().map(|label| Folder {
            name: label.name.clone(),
            holds: match label.id.as_str() {
                "SPAM" => Holds::Junk,
                _ => Holds::Mail,
            },
        });
        Ok(std::iter::once(all).chain(labels).collect())
    }

    /// The id of the label with this name.
    async fn label(&mut self, name: &str) -> Result<Option<String>, Failure> {
        let mut labels = self.labels().await?.iter();
        let label = labels.find(|label| label.name == name);
        Ok(label.map(|label| label.id.clone()))
    }

    /// The mail of a folder after `from`, the oldest first. With no `from`, or one that is too old
    /// for Gmail, that which came since `since`, in milliseconds since 1970, UTC.
    ///
    /// A cursor is the history id up to which the app read the folder. During the first read it also
    /// names the second up to which the app got.
    pub async fn newer(
        &mut self,
        folder: &str,
        from: Option<&str>,
        since: i64,
    ) -> Result<Part, Failure> {
        let label = match folder {
            ALL => None,
            name => {
                let label = self.label(name).await?;
                Some(label.ok_or_else(|| unreadable("the mailbox has no such label"))?)
            }
        };
        let label = label.as_deref();
        let (history, after) = match from.and_then(|from| from.split_once(' ')) {
            Some((history, after)) => (history.to_owned(), after.parse().map_err(unreadable)?),
            None => {
                if let Some(history) = from
                    && let Some(part) = self.changes(label, history).await?
                {
                    return Ok(part);
                }
                (self.profile().await?.history_id, since.div_euclid(1_000))
            }
        };
        let mut ids = self.since(label, after).await?;
        ids.reverse();
        let has_more = ids.len() > AT_ONCE;
        ids.truncate(AT_ONCE);
        let listed = self.headers(label, ids).await?;
        let last = listed
            .last()
            .map_or(after, |last| last.received_at.div_euclid(1_000) - 1);
        let next = has_more.then(|| format!("{history} {}", last.max(after + 1)));
        Ok(Part {
            listed,
            cursor: Some(next.clone().unwrap_or(history)),
            next,
            rest: REST,
        })
    }

    /// The ids of the mails that came after a second, the newest first, as Gmail lists them.
    async fn since(&self, label: Option<&str>, after: i64) -> Result<Vec<String>, Failure> {
        let words = match label {
            Some(_) => format!("after:{after}"),
            None => format!("after:{after} -in:sent -in:drafts"),
        };
        let has_spam = if label == Some("SPAM") {
            "true"
        } else {
            "false"
        };
        let mut query = vec![
            ("q", words.as_str()),
            ("includeSpamTrash", has_spam),
            ("maxResults", "500"),
        ];
        query.extend(label.map(|label| ("labelIds", label)));
        let mut ids = Vec::new();
        let mut page: Option<String> = None;
        loop {
            let mut query = query.clone();
            query.extend(page.as_deref().map(|page| ("pageToken", page)));
            let found: Found = self.get("messages", &query).await?.ok_or_else(gone)?;
            ids.extend(found.messages.into_iter().map(|message| message.id));
            page = found.next_page_token;
            if page.is_none() {
                return Ok(ids);
            }
        }
    }

    /// What came after a history id, or `None` when Gmail no longer knows it.
    async fn changes(&self, label: Option<&str>, history: &str) -> Result<Option<Part>, Failure> {
        let mut query = vec![
            ("startHistoryId", history),
            ("historyTypes", "messageAdded"),
            ("historyTypes", "labelAdded"),
            ("maxResults", "500"),
        ];
        query.extend(label.map(|label| ("labelId", label)));
        let is_wanted = |message: &Message| label.is_some() || holds(None, &message.label_ids);
        let mut ids: Vec<String> = Vec::new();
        let mut last = history.to_owned();
        let mut page: Option<String> = None;
        loop {
            let mut query = query.clone();
            query.extend(page.as_deref().map(|page| ("pageToken", page)));
            let Some(changes) = self.get::<Changes>("history", &query).await? else {
                return Ok(None);
            };
            for change in changes.history {
                if ids.len() >= AT_ONCE {
                    return Ok(Some(Part {
                        listed: self.headers(label, ids).await?,
                        cursor: Some(last.clone()),
                        next: Some(last),
                        rest: REST,
                    }));
                }
                let added = change.messages_added.into_iter().chain(change.labels_added);
                for message in added.map(|added| added.message).filter(is_wanted) {
                    if !ids.contains(&message.id) {
                        ids.push(message.id);
                    }
                }
                last = change.id;
            }
            page = changes.next_page_token;
            if page.is_none() {
                return Ok(Some(Part {
                    listed: self.headers(label, ids).await?,
                    cursor: Some(changes.history_id),
                    ..Part::default()
                }));
            }
        }
    }

    async fn headers(&self, label: Option<&str>, ids: Vec<String>) -> Result<Vec<Listed>, Failure> {
        let every = stream::iter(ids.into_iter().map(|id| self.header(label, id)));
        let every: Vec<_> = every.buffered(SIDE_BY_SIDE).try_collect().await?;
        Ok(every.into_iter().flatten().collect())
    }

    /// The headers of 1 mail, or `None` when the folder of the label does not hold it now.
    async fn header(&self, label: Option<&str>, id: String) -> Result<Option<Listed>, Failure> {
        let query = [
            ("format", "metadata"),
            ("metadataHeaders", "From"),
            ("metadataHeaders", "Subject"),
            ("metadataHeaders", "Message-ID"),
        ];
        let seen = self.get::<Seen>(&format!("messages/{id}"), &query).await?;
        let Some(seen) = seen.filter(|seen| holds(label, &seen.label_ids)) else {
            return Ok(None);
        };
        let lines = seen.payload.headers.iter();
        let lines = lines.map(|Header { name, value }| format!("{name}: {value}\r\n"));
        let head = lines.collect::<String>() + "\r\n";
        Ok(Some(Listed {
            id: seen.id,
            received_at: seen.internal_date.parse().map_err(unreadable)?,
            headers: Headers::read(head.as_bytes()),
        }))
    }

    /// 1 whole mail, or `None` when this folder does not hold it now. Gmail finds a mail by its id
    /// wherever it is, so the app asks for the labels first. It looks at them again in the answer with
    /// the text, because the mail can leave between the 2 questions. `fields` keeps out the `snippet`,
    /// which is a part of the text
    /// (<https://developers.google.com/workspace/gmail/api/reference/rest/v1/users.messages>).
    pub async fn mail(&mut self, folder: &str, id: &str) -> Result<Option<Mail>, Failure> {
        let label = match folder {
            ALL => None,
            name => match self.label(name).await? {
                None => return Ok(None),
                label => label,
            },
        };
        let path = format!("messages/{id}");
        let only_labels = [("format", "minimal"), ("fields", "labelIds")];
        let is_here = |now: &Labelled| holds(label.as_deref(), &now.label_ids);
        let now: Option<Labelled> = self.get(&path, &only_labels).await?;
        if !now.is_some_and(|now| is_here(&now)) {
            return Ok(None);
        }
        let with_text = [("format", "raw"), ("fields", "labelIds,raw")];
        let whole: Option<Whole> = self.get(&path, &with_text).await?;
        let Some(Whole { raw, .. }) = whole.filter(|whole| is_here(&whole.now)) else {
            return Ok(None);
        };
        Ok(Some(Mail::read(&BASE_64.decode(raw).map_err(unreadable)?)))
    }
}
