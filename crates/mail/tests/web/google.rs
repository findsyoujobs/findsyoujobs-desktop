//! A Gmail mailbox that answers as the Gmail API does
//! (<https://developers.google.com/workspace/gmail/api/reference/rest>).

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use base64::Engine;
use base64::prelude::BASE64_URL_SAFE;
use serde_json::{Value, json};
use url::Url;

use super::{Answer, Outcome, Request, Server};

pub const ADDRESS: &str = "asha.raman.jobs@gmail.com";
const AT: &str = "/gmail/v1/users/me/";

struct Kept {
    id: String,
    received_at: i64,
    labels: Vec<String>,
    raw: Vec<u8>,
}

/// A place in the history: the mail that got these labels then, and whether it was new.
struct Event {
    id: u64,
    mail: String,
    labels: Vec<String>,
    is_new: bool,
}

#[derive(Default)]
struct State {
    address: String,
    labels: Vec<(String, String)>,
    mails: Vec<Kept>,
    events: Vec<Event>,
    /// Gmail forgot what came before this place in the history.
    forgot: u64,
    /// The token that counts now.
    access: String,
    issued: usize,
    /// The API answers this to every question, while it is set.
    broken: Option<(u16, Value)>,
    asked: Vec<String>,
}

impl State {
    fn history(&self) -> u64 {
        1_000 + u64::try_from(self.events.len()).unwrap_or(0)
    }

    fn issue(&mut self) {
        self.issued += 1;
        self.access = format!("access-{}", self.issued);
    }

    fn answer(&mut self, asked: &Request) -> Answer {
        self.asked.push(format!("{} {}", asked.method, asked.path));
        if asked.token.as_ref() != Some(&self.access) {
            return Answer::json(401, &refusal(401, "authError"));
        }
        if let Some((status, body)) = &self.broken {
            return Answer::json(*status, body);
        }
        let path = asked.path.split('?').next().unwrap_or_default();
        let found = match path
            .strip_prefix(AT)
            .map(|path| path.split('/').collect::<Vec<_>>())
            .as_deref()
        {
            Some(["profile"]) => Some(json!({
                "emailAddress": self.address,
                "messagesTotal": self.mails.len(),
                "historyId": self.history().to_string(),
            })),
            Some(["labels"]) => Some(self.every_label()),
            Some(["messages"]) => Some(self.list(asked)),
            Some(["messages", id]) => self.message(id, asked),
            Some(["history"]) => self.changes(asked),
            _ => None,
        };
        match found {
            Some(found) => Answer::json(200, &found),
            None => Answer::json(404, &refusal(404, "notFound")),
        }
    }

    fn every_label(&self) -> Value {
        let system = [
            "INBOX",
            "SENT",
            "SPAM",
            "TRASH",
            "DRAFT",
            "UNREAD",
            "CATEGORY_UPDATES",
        ];
        let system = system.map(|id| json!({ "id": id, "name": id, "type": "system" }));
        let user = self.labels.iter();
        let user = user.map(|(id, name)| json!({ "id": id, "name": name, "type": "user" }));
        json!({ "labels": system.into_iter().chain(user).collect::<Vec<_>>() })
    }

    fn list(&self, asked: &Request) -> Value {
        let words = asked.value("q").unwrap_or_default();
        let after = words
            .split(' ')
            .find_map(|word| word.strip_prefix("after:")?.parse::<i64>().ok());
        let has_spam = asked.value("includeSpamTrash").as_deref() == Some("true");
        let is_found = |mail: &&Kept| {
            let has = |label: &str| mail.labels.iter().any(|one| one == label);
            after.is_none_or(|after| mail.received_at.div_euclid(1_000) >= after)
                && asked.all("labelIds").iter().all(|label| has(label))
                && (has_spam || !(has("SPAM") || has("TRASH")))
                && !(words.contains("-in:sent") && has("SENT"))
                && !(words.contains("-in:drafts") && has("DRAFT"))
        };
        let mut found: Vec<_> = self.mails.iter().filter(is_found).collect();
        found.sort_by_key(|mail| std::cmp::Reverse(mail.received_at));
        let start = asked
            .value("pageToken")
            .and_then(|page| page.parse().ok())
            .unwrap_or(0);
        let most = asked
            .value("maxResults")
            .and_then(|most| most.parse().ok())
            .unwrap_or(100);
        let page: Vec<_> = found.iter().skip(start).take(most).collect();
        let mut answer = json!({ "resultSizeEstimate": found.len() });
        if !page.is_empty() {
            let page = page
                .iter()
                .map(|mail| json!({ "id": mail.id, "threadId": mail.id }));
            answer["messages"] = page.collect();
        }
        if start + most < found.len() {
            answer["nextPageToken"] = json!((start + most).to_string());
        }
        answer
    }

    fn message(&self, id: &str, asked: &Request) -> Option<Value> {
        let mail = self.mails.iter().find(|mail| mail.id == id)?;
        let mut answer = json!({
            "id": mail.id,
            "threadId": mail.id,
            "labelIds": mail.labels,
            "internalDate": mail.received_at.to_string(),
        });
        match asked.value("format").as_deref() {
            Some("raw") => answer["raw"] = json!(BASE64_URL_SAFE.encode(&mail.raw)),
            Some("metadata") => {
                let raw = String::from_utf8_lossy(&mail.raw).replace("\r\n", "\n");
                let head = raw.split("\n\n").next().unwrap_or_default();
                let lines = head.lines().filter_map(|line| line.split_once(": "));
                let wanted = asked.all("metadataHeaders");
                let is_wanted =
                    |name: &str| wanted.iter().any(|one| one.eq_ignore_ascii_case(name));
                let lines = lines.filter(|(name, _)| is_wanted(name));
                let lines = lines.map(|(name, value)| json!({ "name": name, "value": value }));
                answer["payload"] = json!({ "headers": lines.collect::<Vec<_>>() });
            }
            _ => return None,
        }
        Some(answer)
    }

    fn changes(&self, asked: &Request) -> Option<Value> {
        let start: u64 = asked.value("startHistoryId")?.parse().ok()?;
        if start < self.forgot {
            return None;
        }
        let kinds = asked.all("historyTypes");
        let label = asked.value("labelId");
        let is_asked = |event: &&Event| {
            let kind = if event.is_new {
                "messageAdded"
            } else {
                "labelAdded"
            };
            event.id > start
                && kinds.iter().any(|one| one == kind)
                && label
                    .as_ref()
                    .is_none_or(|label| event.labels.contains(label))
        };
        let events: Vec<_> = self.events.iter().filter(is_asked).collect();
        let mut answer = json!({ "historyId": self.history().to_string() });
        if !events.is_empty() {
            let events = events.iter().map(|event| {
                let name = if event.is_new {
                    "messagesAdded"
                } else {
                    "labelsAdded"
                };
                let mail =
                    json!({ "id": event.mail, "threadId": event.mail, "labelIds": event.labels });
                json!({ "id": event.id.to_string(), name: [{ "message": mail }] })
            });
            answer["history"] = events.collect();
        }
        Some(answer)
    }

    fn log(&mut self, mail: &str, labels: Vec<String>, is_new: bool) {
        let id = self.history() + 1;
        self.events.push(Event {
            id,
            mail: mail.to_owned(),
            labels,
            is_new,
        });
    }
}

/// What Google says when it refuses a question.
pub fn refusal(code: u16, reason: &str) -> Value {
    json!({ "error": { "code": code, "message": "No.", "errors": [{ "domain": "global", "reason": reason }] } })
}

pub struct FakeGoogle {
    server: Server,
    state: Arc<Mutex<State>>,
}

impl FakeGoogle {
    pub async fn start() -> Outcome<Self> {
        let state = Arc::new(Mutex::new(State {
            address: ADDRESS.to_owned(),
            ..State::default()
        }));
        let kept = Arc::clone(&state);
        let server = Server::start(move |asked| locked(&kept).answer(asked)).await?;
        Ok(Self { server, state })
    }

    fn state(&self) -> MutexGuard<'_, State> {
        locked(&self.state)
    }

    pub fn authority(&self) -> &[u8] {
        self.server.authority()
    }

    /// Where the API answers.
    pub fn api(&self) -> Outcome<Url> {
        self.server.url(AT.trim_start_matches('/'))
    }

    /// An access token, as a sign-in gives it.
    pub fn access(&self) -> String {
        let mut state = self.state();
        state.issue();
        state.access.clone()
    }

    /// Ends the sign-in, as Google does when the candidate takes the access back.
    pub fn sign_out(&self) {
        self.state().access.clear();
    }

    /// Answers every question with this, until `None` ends it.
    pub fn break_with(&self, answer: Option<(u16, Value)>) {
        self.state().broken = answer;
    }

    /// Forgets the history up to now, as Gmail does after about 1 week.
    pub fn forget_history(&self) {
        let mut state = self.state();
        state.forgot = state.history() + 1;
        state.log("nothing", Vec::new(), true);
    }

    pub fn add_label(&self, id: &str, name: &str) {
        self.state().labels.push((id.to_owned(), name.to_owned()));
    }

    /// Puts a mail in the mailbox, as if it came at `received_at`, and returns its id.
    pub fn deliver(&self, labels: &[&str], received_at: i64, raw: &[u8]) -> String {
        let mut state = self.state();
        let id = format!("{:016x}", 0x18c0_0000_0000_0000_u64 + state.history());
        let labels: Vec<String> = labels.iter().map(ToString::to_string).collect();
        state.log(&id, labels.clone(), true);
        state.mails.push(Kept {
            id: id.clone(),
            received_at,
            labels,
            raw: raw.to_vec(),
        });
        id
    }

    /// Puts a label on a mail, as the candidate does by hand.
    pub fn label(&self, id: &str, label: &str) {
        let mut state = self.state();
        let Some(mail) = state.mails.iter_mut().find(|mail| mail.id == id) else {
            return;
        };
        mail.labels.push(label.to_owned());
        let labels = mail.labels.clone();
        state.log(id, labels, false);
    }

    pub fn delete(&self, id: &str) {
        self.state().mails.retain(|mail| mail.id != id);
    }

    /// Every question to the API since the last call, without the ones for a token.
    pub fn asked(&self) -> Vec<String> {
        std::mem::take(&mut self.state().asked)
    }
}

fn locked(state: &Mutex<State>) -> MutexGuard<'_, State> {
    state.lock().unwrap_or_else(PoisonError::into_inner)
}
