//! A Gmail mailbox that answers as the Gmail API and Google's token server do
//! (<https://developers.google.com/workspace/gmail/api/reference/rest>,
//! <https://developers.google.com/identity/protocols/oauth2/native-app>).

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use base64::Engine;
use base64::prelude::{BASE64_URL_SAFE, BASE64_URL_SAFE_NO_PAD};
use findsyoujobs_mail::oauth::App;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tokio::sync::watch;
use url::Url;

use super::{Answer, Outcome, Request, Server};

pub const ADDRESS: &str = "asha.raman.jobs@gmail.com";
const ID: &str = "an-app.apps.googleusercontent.com";
const SECRET: &str = "an-app-secret";
const SCOPE: &str = "https://www.googleapis.com/auth/gmail.readonly";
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
    codes: HashMap<String, (String, String)>,
    /// The secret that the app must know.
    secret: String,
    /// The tokens that count now.
    access: String,
    refresh: String,
    scope: String,
    issued: usize,
    /// The API answers this to every question, while it is set.
    broken: Option<(u16, Value)>,
    /// How many mails the app may still ask for, if there is a limit.
    left: Option<usize>,
    /// The labels that a mail gets once the app knows its labels now.
    next_labels: Option<Vec<String>>,
    asked: Vec<String>,
    revoked: watch::Sender<Option<String>>,
}

impl State {
    fn history(&self) -> u64 {
        1_000 + u64::try_from(self.events.len()).unwrap_or(0)
    }

    fn issue(&mut self) -> Value {
        self.issued += 1;
        self.access = format!("access-{}", self.issued);
        json!({ "access_token": self.access, "expires_in": 3599, "scope": self.scope, "token_type": "Bearer" })
    }

    fn tokens(&mut self, asked: &Request) -> Answer {
        let refused = |status, error: &str, words: &str| {
            Answer::json(
                status,
                &json!({ "error": error, "error_description": words }),
            )
        };
        let no = |error: &str| refused(400, error, "Bad Request");
        if asked.field("client_id") != ID {
            return refused(401, "invalid_client", "The OAuth client was not found.");
        }
        match asked.field("client_secret") {
            "" => return refused(400, "invalid_request", "client_secret is missing."),
            secret if secret == self.secret => {}
            _ => {
                let words = "The provided client secret is invalid.";
                return refused(401, "invalid_client", words);
            }
        }
        match asked.field("grant_type") {
            "authorization_code" => {
                let Some((challenge, back)) = self.codes.remove(asked.field("code")) else {
                    return no("invalid_grant");
                };
                let proof =
                    BASE64_URL_SAFE_NO_PAD.encode(Sha256::digest(asked.field("code_verifier")));
                if proof != challenge || back != asked.field("redirect_uri") {
                    return no("invalid_grant");
                }
                self.refresh = format!("refresh-{}", self.issued);
                let mut tokens = self.issue();
                tokens["refresh_token"] = json!(self.refresh);
                Answer::json(200, &tokens)
            }
            "refresh_token"
                if !self.refresh.is_empty() && asked.field("refresh_token") == self.refresh =>
            {
                Answer::json(200, &self.issue())
            }
            _ => no("invalid_grant"),
        }
    }

    fn answer(&mut self, asked: &Request) -> Answer {
        if asked.method == "POST" && asked.path == "/token" {
            return self.tokens(asked);
        }
        if asked.method == "POST" && asked.path == "/revoke" {
            let token = asked.field("token").to_owned();
            self.revoked.send_replace(Some(token));
            return Answer::json(200, &json!({}));
        }
        self.asked.push(format!("{} {}", asked.method, asked.path));
        if asked.token.as_ref() != Some(&self.access) {
            return Answer::json(401, &refusal(401, "authError"));
        }
        if let Some((status, body)) = &self.broken {
            return Answer::json(*status, body);
        }
        let path = asked.path.split('?').next().unwrap_or_default();
        if path.contains("/messages/") && self.left == Some(0) {
            return Answer::json(403, &refusal(403, "userRateLimitExceeded"));
        }
        if path.contains("/messages/") {
            self.left = self.left.map(|left| left - 1);
        }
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
        if asked.value("format").as_deref() == Some("minimal")
            && let Some(labels) = self.next_labels.take()
            && let Some(mail) = self.mails.iter_mut().find(|mail| path.ends_with(&mail.id))
        {
            mail.labels = labels;
        }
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
        let raw = String::from_utf8_lossy(&mail.raw).replace("\r\n", "\n");
        let (head, text) = raw.split_once("\n\n").unwrap_or_default();
        let mut answer = json!({
            "id": mail.id,
            "threadId": mail.id,
            "labelIds": mail.labels,
            "snippet": text.chars().take(100).collect::<String>(),
            "internalDate": mail.received_at.to_string(),
        });
        match asked.value("format").as_deref() {
            Some("raw") => answer["raw"] = json!(BASE64_URL_SAFE.encode(&mail.raw)),
            Some("metadata") => {
                let lines = head.lines().filter_map(|line| line.split_once(": "));
                let wanted = asked.all("metadataHeaders");
                let is_wanted =
                    |name: &str| wanted.iter().any(|one| one.eq_ignore_ascii_case(name));
                let lines = lines.filter(|(name, _)| is_wanted(name));
                let lines = lines.map(|(name, value)| json!({ "name": name, "value": value }));
                answer["payload"] = json!({ "headers": lines.collect::<Vec<_>>() });
            }
            Some("minimal") => {}
            _ => return None,
        }
        if let (Some(fields), Some(answer)) = (asked.value("fields"), answer.as_object_mut()) {
            answer.retain(|name, _| fields.split(',').any(|field| field == name));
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
            scope: SCOPE.to_owned(),
            secret: SECRET.to_owned(),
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

    /// The address before every path of this Google.
    pub fn address(&self) -> Outcome<Url> {
        self.server.url("")
    }

    /// Where the API answers.
    pub fn api(&self) -> Outcome<Url> {
        self.server.url(AT.trim_start_matches('/'))
    }

    /// The app as this Google knows it.
    pub fn app(&self) -> Outcome<App> {
        Ok(App {
            id: ID.to_owned(),
            secret: SECRET.to_owned(),
            consent: self.server.url("o/oauth2/v2/auth")?,
            tokens: self.server.url("token")?,
            revoke: self.server.url("revoke")?,
            api: self.api()?,
        })
    }

    /// An access token, as a sign-in gives it.
    pub fn access(&self) -> String {
        let mut state = self.state();
        state.issue();
        state.access.clone()
    }

    /// What Google's page does once the candidate said yes there: the address that it sends their
    /// browser to.
    pub fn says_yes(&self, page: &Url) -> Outcome<Url> {
        let asked = Request {
            path: page.to_string(),
            ..Request::default()
        };
        let value = |name: &str| asked.value(name).ok_or(format!("the page has no {name}"));
        assert_eq!(value("client_id")?, ID);
        assert_eq!(value("response_type")?, "code");
        assert_eq!(value("scope")?, SCOPE);
        assert_eq!(value("code_challenge_method")?, "S256");
        let back = value("redirect_uri")?;
        let code = format!("4/code-{}", self.state().codes.len());
        let kept = (value("code_challenge")?, back.clone());
        self.state().codes.insert(code.clone(), kept);
        let (state, scope) = (value("state")?, self.state().scope.clone());
        let answer = [("state", state), ("code", code), ("scope", scope)];
        Ok(Url::parse_with_params(&back, answer)?)
    }

    /// The same, once the candidate said no.
    pub fn says_no(&self, page: &Url) -> Outcome<Url> {
        let value = |name: &str| {
            let mut pairs = page.query_pairs();
            pairs.find_map(|(key, value)| (key == name).then(|| value.into_owned()))
        };
        let back = value("redirect_uri").ok_or("the page has no redirect_uri")?;
        let state = value("state").ok_or("the page has no state")?;
        let answer = [("error", "access_denied"), ("state", &state)];
        Ok(Url::parse_with_params(&back, answer)?)
    }

    /// The scope that the candidate leaves checked.
    pub fn grants(&self, scope: &str) {
        scope.clone_into(&mut self.state().scope);
    }

    /// Refuses the app from now on, as Google does once its registration has another secret.
    pub fn refuse_app(&self) {
        "another-secret".clone_into(&mut self.state().secret);
    }

    /// Ends the sign-in, as Google does when the candidate takes the access back.
    pub fn sign_out(&self) {
        let mut state = self.state();
        state.refresh.clear();
        state.access.clear();
    }

    /// The token of the sign-in that the app ended, once it told Google.
    pub async fn revoked(&self) -> String {
        let mut told = self.state().revoked.subscribe();
        let token = told.wait_for(Option::is_some).await;
        token
            .map_or_else(|_| None, |token| token.clone())
            .unwrap_or_default()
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

    /// Answers this many questions for a mail, and refuses the next ones as Gmail's quota does.
    pub fn allows(&self, mails: usize) {
        self.state().left = Some(mails);
    }

    /// Gives the mail that the app asks for next these labels, right after the answer with its labels now.
    pub fn labels_after_the_next_answer(&self, labels: &[&str]) {
        let labels = labels.iter().map(ToString::to_string).collect();
        self.state().next_labels = Some(labels);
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

    /// Takes a label off a mail. The app does not ask for this kind of change.
    pub fn unlabel(&self, id: &str, label: &str) {
        let mut state = self.state();
        if let Some(mail) = state.mails.iter_mut().find(|mail| mail.id == id) {
            mail.labels.retain(|one| one != label);
        }
    }

    /// Deletes a label, which takes it off every mail.
    pub fn drop_label(&self, label: &str) {
        let mut state = self.state();
        state.labels.retain(|(id, _)| id != label);
        for mail in &mut state.mails {
            mail.labels.retain(|one| one != label);
        }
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
