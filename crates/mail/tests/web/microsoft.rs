//! A mailbox that answers as Microsoft Graph and Microsoft's token server do
//! (<https://learn.microsoft.com/en-us/graph/api/message-delta>,
//! <https://learn.microsoft.com/en-us/entra/identity-platform/v2-oauth2-auth-code-flow>).

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use base64::Engine;
use base64::prelude::BASE64_URL_SAFE_NO_PAD;
use findsyoujobs_mail::message::Headers;
use findsyoujobs_mail::oauth::App;
use mail_parser::DateTime;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use url::{Position, Url};

use super::{Answer, Outcome, Request, Server};

pub const ADDRESS: &str = "asha.raman.jobs@outlook.com";
const ID: &str = "11112222-bbbb-3333-cccc-4444dddd5555";
const SCOPE: &str = "openid email offline_access https://graph.microsoft.com/Mail.Read";
const AT: &str = "/v1.0/me/";
/// What Microsoft writes after the sentence of an error.
const NUMBERS: &str = "Trace ID: 0000aaaa-11bb-cccc-dd22-eeeeee333333 Correlation ID: aaaa0000-bb11-2222-33cc-444444dddddd Timestamp: 2026-12-02 09:14:02Z";
/// The right to read mail, in the 2 ways that Microsoft writes it.
const GIVEN: [&str; 2] = [
    "openid email Mail.Read",
    "https://graph.microsoft.com/mail.read",
];
/// The folders of each mailbox: the name that Microsoft knows, and the name that the candidate sees.
const FOLDERS: [(&str, &str); 6] = [
    ("inbox", "Inbox"),
    ("junkemail", "Junk Email"),
    ("deleteditems", "Deleted Items"),
    ("sentitems", "Sent Items"),
    ("drafts", "Drafts"),
    ("outbox", "Outbox"),
];

struct Directory {
    id: String,
    above: Option<String>,
    name: String,
    is_search: bool,
}

struct Kept {
    id: String,
    folder: String,
    received_at: i64,
    raw: Vec<u8>,
}

/// What changed in a folder.
#[derive(Clone, Copy, PartialEq, Eq)]
enum What {
    Came,
    /// The candidate read it.
    Changed,
    Left,
}

struct Change {
    folder: String,
    mail: String,
    what: What,
}

#[derive(Default)]
struct State {
    /// The address before every path of this Microsoft.
    base: String,
    folders: Vec<Directory>,
    mails: Vec<Kept>,
    changes: Vec<Change>,
    /// The tokens for a place before this one in the changes say nothing any more.
    forgot: usize,
    /// How Microsoft answers such a token.
    forgets_with: u16,
    has_mailbox: bool,
    knows_app: bool,
    names_address: bool,
    codes: HashMap<String, (String, String)>,
    access: String,
    refresh: Vec<String>,
    issued: usize,
    delivered: usize,
    /// The API answers this to every question, while it is set.
    broken: Option<(u16, Value)>,
    /// The address that the next link names, when it is not its own.
    elsewhere: Option<String>,
    asked: Vec<String>,
}

fn refused(status: u16, error: &str, sentence: &str) -> Answer {
    let words = format!("{sentence}\r\n{NUMBERS}");
    Answer::json(
        status,
        &json!({ "error": error, "error_description": words }),
    )
}

impl State {
    fn tokens(&mut self, asked: &Request) -> Answer {
        if !self.knows_app || asked.field("client_id") != ID {
            let words = "AADSTS700016: The application was not found in the directory.";
            return refused(400, "unauthorized_client", words);
        }
        if asked.form.contains_key("client_secret") {
            let words = "AADSTS90023: Public clients can't send a client secret.";
            return refused(401, "invalid_client", words);
        }
        let ended = || {
            let words = "AADSTS700082: The refresh token has expired due to inactivity.";
            refused(400, "invalid_grant", words)
        };
        match asked.field("grant_type") {
            "authorization_code" => {
                let proof =
                    BASE64_URL_SAFE_NO_PAD.encode(Sha256::digest(asked.field("code_verifier")));
                let back = asked.field("redirect_uri").to_owned();
                if self.codes.remove(asked.field("code")) != Some((proof, back)) {
                    return ended();
                }
                Answer::json(200, &self.issue())
            }
            "refresh_token"
                if self
                    .refresh
                    .iter()
                    .any(|one| one == asked.field("refresh_token")) =>
            {
                Answer::json(200, &self.issue())
            }
            _ => ended(),
        }
    }

    fn issue(&mut self) -> Value {
        self.access = format!("access-{}", self.issued);
        self.refresh.push(format!("refresh-{}", self.issued));
        self.issued += 1;
        let mut person = json!({ "aud": ID, "sub": "asha" });
        if self.names_address {
            person["email"] = json!(ADDRESS);
        }
        let part = |part: &Value| BASE64_URL_SAFE_NO_PAD.encode(part.to_string());
        json!({
            "token_type": "Bearer",
            "scope": GIVEN[self.issued % GIVEN.len()],
            "expires_in": 3599,
            "access_token": self.access,
            "refresh_token": self.refresh.last(),
            "id_token": format!("{}.{}.c2ln", part(&json!({ "alg": "RS256" })), part(&person)),
        })
    }

    fn answer(&mut self, asked: &Request) -> Answer {
        if asked.method == "POST" && asked.path == "/common/oauth2/v2.0/token" {
            return self.tokens(asked);
        }
        self.asked.push(format!("{} {}", asked.method, asked.path));
        if asked.token.as_ref() != Some(&self.access) {
            return Answer::json(401, &refusal("InvalidAuthenticationToken"));
        }
        if let Some((status, body)) = &self.broken {
            return Answer::json(*status, body);
        }
        if !self.has_mailbox {
            return Answer::json(404, &refusal("MailboxNotEnabledForRESTAPI"));
        }
        let path = asked.path.split('?').next().unwrap_or_default();
        let parts = path.strip_prefix(AT).unwrap_or_default();
        let found = match parts.split('/').collect::<Vec<_>>().as_slice() {
            ["mailFolders"] => Some(self.list(None, asked)),
            ["mailFolders", id, "childFolders"] => Some(self.list(Some(id), asked)),
            ["mailFolders", id, "messages", "delta"] => match self.delta(id, asked) {
                Ok(found) => found,
                Err(answer) => return answer,
            },
            ["mailFolders", id] => self.folder(id).map(|one| self.described(one)),
            ["messages", id] => self.mails.iter().find(|one| one.id == *id).map(message),
            ["messages", id, "$value"] => {
                if let Some(mail) = self.mails.iter().find(|one| one.id == *id) {
                    return Answer {
                        status: 200,
                        body: mail.raw.clone(),
                    };
                }
                None
            }
            _ => None,
        };
        match found {
            Some(found) => Answer::json(200, &selected(found, asked)),
            None => Answer::json(404, &refusal("ErrorItemNotFound")),
        }
    }

    /// The folder with this id. Microsoft takes its own names for it too.
    fn folder(&self, id: &str) -> Option<&Directory> {
        let known = FOLDERS.iter().position(|(name, _)| *name == id);
        let known = known.and_then(|at| self.folders.get(at));
        known.or_else(|| self.folders.iter().find(|one| one.id == id))
    }

    fn described(&self, folder: &Directory) -> Value {
        let below = self.folders.iter();
        let below = below.filter(|one| one.above.as_ref() == Some(&folder.id));
        let mut described = json!({
            "id": folder.id,
            "displayName": folder.name,
            "childFolderCount": below.count(),
            "totalItemCount": self.mails.iter().filter(|mail| mail.folder == folder.id).count(),
        });
        if folder.is_search {
            described["@odata.type"] = json!("#microsoft.graph.mailSearchFolder");
        }
        described
    }

    fn list(&self, above: Option<&str>, asked: &Request) -> Value {
        let below = self
            .folders
            .iter()
            .filter(|one| one.above.as_deref() == above);
        let below: Vec<_> = below.collect();
        let number = |name| asked.value(name).and_then(|it| it.parse::<usize>().ok());
        let (most, start) = (
            number("$top").unwrap_or(10),
            number("$skip").unwrap_or_default(),
        );
        let page = below.iter().skip(start).take(most);
        let mut answer =
            json!({ "value": page.map(|one| self.described(one)).collect::<Vec<_>>() });
        if start + most < below.len() {
            let path = asked.path.split("&$skip").next().unwrap_or_default();
            let next = format!("{}{path}&$skip={}", self.base, start + most);
            answer["@odata.nextLink"] = json!(next);
        }
        answer
    }

    /// What is in a folder, or what changed there. A token names the place in the changes where its round began,
    /// and how much of the round the app has.
    fn delta(&self, id: &str, asked: &Request) -> Result<Option<Value>, Answer> {
        let Some(folder) = self.folder(id).map(|folder| folder.id.as_str()) else {
            return Ok(None);
        };
        let wish = asked.prefer.as_deref().unwrap_or_default();
        let most = wish.strip_prefix("odata.maxpagesize=");
        let most = most.and_then(|most| most.parse().ok()).unwrap_or(10);
        let token = asked
            .value("$skiptoken")
            .or_else(|| asked.value("$deltatoken"));
        let numbers: Vec<usize> = token
            .iter()
            .flat_map(|token| token.split('_'))
            .filter_map(|number| number.parse().ok())
            .collect();
        let (from, to, start) = match numbers[..] {
            [from, to, start] => (Some(from), to, start),
            [from] => (Some(from), self.changes.len(), 0),
            _ => (None, self.changes.len(), 0),
        };
        if from.is_some_and(|from| from > 0 && from < self.forgot) {
            return Err(Answer::json(
                self.forgets_with,
                &refusal("SyncStateNotFound"),
            ));
        }
        let from = from.unwrap_or_default();
        let round = if from == 0 {
            self.everything(folder, asked, to)
        } else {
            self.since(folder, from, to)
        };
        let page: Vec<_> = round.iter().skip(start).take(most).cloned().collect();
        let here = format!("{}{AT}mailFolders/{folder}/messages/delta", self.base);
        let mut answer = json!({ "value": page });
        if start + most < round.len() {
            let token = format!("{from}_{to}_{}", start + most);
            let filter = asked.value("$filter").map(|it| it.replace(' ', "+"));
            let filter = filter.map_or(String::new(), |filter| format!("&$filter={filter}"));
            let select = asked.value("$select").unwrap_or_default();
            let here = self.elsewhere.as_ref().unwrap_or(&here);
            let next = format!("{here}?$skiptoken={token}&$select={select}{filter}");
            answer["@odata.nextLink"] = json!(next);
        } else {
            let select = asked.value("$select").unwrap_or_default();
            let delta = format!("{here}?$deltatoken={to}&$select={select}");
            answer["@odata.deltaLink"] = json!(delta);
        }
        Ok(Some(answer))
    }

    /// The mail of a folder that came at the time of the filter or later. Microsoft promises no order, so the
    /// newest is first here.
    fn everything(&self, folder: &str, asked: &Request, to: usize) -> Vec<Value> {
        let since = asked.value("$filter").and_then(|filter| {
            let since = filter.strip_prefix("receivedDateTime ge ")?.to_owned();
            DateTime::parse_rfc3339(&since)
        });
        let since = since.map_or(i64::MIN, |since| since.to_timestamp() * 1_000);
        let known = |mail: &&Kept| {
            let mut changes = self.changes[..to].iter();
            changes.any(|change| change.mail == mail.id)
        };
        let here = self.mails.iter().filter(|mail| mail.folder == folder);
        let mut here: Vec<_> = here
            .filter(known)
            .filter(|mail| mail.received_at >= since)
            .collect();
        here.sort_by_key(|mail| std::cmp::Reverse(mail.received_at));
        here.into_iter().map(message).collect()
    }

    fn since(&self, folder: &str, from: usize, to: usize) -> Vec<Value> {
        let changes = self.changes[from..to].iter();
        let changes = changes.filter(|change| change.folder == folder);
        let changes = changes.filter_map(|change| {
            let mail = self.mails.iter().find(|mail| mail.id == change.mail);
            match change.what {
                What::Came => mail.filter(|mail| mail.folder == folder).map(message),
                What::Changed => mail.map(|mail| json!({ "id": mail.id, "isRead": true })),
                What::Left => {
                    Some(json!({ "id": change.mail, "@removed": { "reason": "deleted" } }))
                }
            }
        });
        changes.collect()
    }

    fn log(&mut self, folder: &str, mail: &str, what: What) {
        self.changes.push(Change {
            folder: folder.to_owned(),
            mail: mail.to_owned(),
            what,
        });
    }
}

/// A mail as Microsoft describes it, with the text that the app must leave out.
fn message(mail: &Kept) -> Value {
    let raw = String::from_utf8_lossy(&mail.raw).replace("\r\n", "\n");
    let text = raw.split_once("\n\n").unwrap_or_default().1;
    let headers = Headers::read(&mail.raw);
    json!({
        "id": mail.id,
        "receivedDateTime": DateTime::from_timestamp(mail.received_at.div_euclid(1_000)).to_rfc3339(),
        "subject": headers.subject,
        "internetMessageId": headers.message_id.map(|id| format!("<{id}>")),
        "from": { "emailAddress": { "name": headers.sender_name, "address": headers.sender } },
        "parentFolderId": mail.folder,
        "bodyPreview": text.chars().take(255).collect::<String>(),
        "body": { "contentType": "text", "content": text },
    })
}

/// Leaves only what the question selects, and what Microsoft always answers.
fn selected(mut found: Value, asked: &Request) -> Value {
    let Some(select) = asked.value("$select") else {
        return found;
    };
    let keep = |one: &mut Value| {
        if let Some(one) = one.as_object_mut() {
            let is_kept = |name: &String| {
                name == "id" || name.starts_with('@') || select.split(',').any(|it| it == name)
            };
            one.retain(|name, _| is_kept(name));
        }
    };
    match found.get_mut("value").and_then(Value::as_array_mut) {
        Some(every) => every.iter_mut().for_each(keep),
        None => keep(&mut found),
    }
    found
}

/// What Microsoft Graph says when it refuses a question.
pub fn refusal(code: &str) -> Value {
    json!({ "error": { "code": code, "message": "No.", "innerError": { "request-id": "1" } } })
}

pub struct FakeMicrosoft {
    server: Server,
    state: Arc<Mutex<State>>,
}

impl FakeMicrosoft {
    pub async fn start() -> Outcome<Self> {
        let folders = FOLDERS.iter().enumerate();
        let folders = folders.map(|(at, (_, name))| Directory {
            id: format!("AQMk-{at}"),
            above: None,
            name: (*name).to_owned(),
            is_search: false,
        });
        let state = Arc::new(Mutex::new(State {
            folders: folders.collect(),
            forgets_with: 410,
            has_mailbox: true,
            knows_app: true,
            names_address: true,
            ..State::default()
        }));
        let kept = Arc::clone(&state);
        let server = Server::start(move |asked| locked(&kept).answer(asked)).await?;
        let base = server.url("")?.to_string();
        base.trim_end_matches('/')
            .clone_into(&mut locked(&state).base);
        Ok(Self { server, state })
    }

    fn state(&self) -> MutexGuard<'_, State> {
        locked(&self.state)
    }

    pub fn authority(&self) -> &[u8] {
        self.server.authority()
    }

    /// The address before every path of this Microsoft.
    pub fn address(&self) -> Outcome<Url> {
        self.server.url("")
    }

    /// Where the API answers.
    pub fn api(&self) -> Outcome<Url> {
        self.server.url(AT.trim_start_matches('/'))
    }

    /// The app as this Microsoft knows it, with the paths of the real one.
    pub fn app(&self) -> Outcome<App> {
        let app = App::microsoft(ID)?;
        let base = self.address()?;
        let here = |real: Url| base.join(&real[Position::BeforePath..]);
        Ok(App {
            consent: here(app.consent)?,
            tokens: here(app.tokens)?,
            api: here(app.api)?,
            ..app
        })
    }

    /// An access token, as a sign-in gives it.
    pub fn access(&self) -> String {
        let mut state = self.state();
        state.issue();
        state.access.clone()
    }

    /// What Microsoft's page does once the candidate said yes there: the address that it sends their browser
    /// to.
    pub fn says_yes(&self, page: &Url) -> Outcome<Url> {
        let value = |name| answered(page, name);
        assert_eq!(value("client_id")?, ID);
        assert_eq!(value("response_type")?, "code");
        assert_eq!(value("scope")?, SCOPE);
        assert_eq!(value("prompt")?, "select_account");
        assert_eq!(value("code_challenge_method")?, "S256");
        let back = value("redirect_uri")?;
        assert!(back.starts_with("http://localhost:"), "{back}");
        let code = format!("M.C5_code-{}", self.state().codes.len());
        let kept = (value("code_challenge")?, back.clone());
        self.state().codes.insert(code.clone(), kept);
        let answer = [("code", code), ("state", value("state")?)];
        Ok(Url::parse_with_params(&back, answer)?)
    }

    /// The same, once the candidate said no.
    pub fn says_no(&self, page: &Url) -> Outcome<Url> {
        let words = "AADSTS65004: User declined to consent to access the app.";
        Self::sends_back(page, words)
    }

    /// The same, when only an administrator of the candidate's employer can say yes.
    pub fn asks_an_administrator(&self, page: &Url) -> Outcome<Url> {
        Self::sends_back(page, "AADSTS90094: Administrator consent is required.")
    }

    fn sends_back(page: &Url, sentence: &str) -> Outcome<Url> {
        let words = format!("{sentence} {NUMBERS}");
        let state = answered(page, "state")?;
        let answer = [
            ("error", "access_denied"),
            ("error_subcode", "cancel"),
            ("state", &state),
            ("error_description", &words),
        ];
        Ok(Url::parse_with_params(
            &answered(page, "redirect_uri")?,
            answer,
        )?)
    }

    /// Refuses the app from now on, as Microsoft does once its registration is gone.
    pub fn refuse_app(&self) {
        self.state().knows_app = false;
    }

    /// The account has no mail at Microsoft, like one that somebody made with an address elsewhere.
    pub fn has_no_mailbox(&self) {
        self.state().has_mailbox = false;
    }

    /// The id token names no address, as for an account whose employer wrote none down.
    pub fn names_no_address(&self) {
        self.state().names_address = false;
    }

    /// Ends the sign-in, as Microsoft does when the candidate takes the access back.
    pub fn sign_out(&self) {
        let mut state = self.state();
        state.refresh.clear();
        state.access.clear();
    }

    /// Ends each refresh token but the newest, as 90 days do.
    pub fn ends_older_tokens(&self) {
        let mut state = self.state();
        let newest = state.refresh.pop();
        state.refresh = newest.into_iter().collect();
    }

    /// Answers every question with this, until `None` ends it.
    pub fn break_with(&self, answer: Option<(u16, Value)>) {
        self.state().broken = answer;
    }

    /// Names this address as the next one of a part, in place of its own.
    pub fn sends_elsewhere(&self, address: &str) {
        self.state().elsewhere = Some(address.to_owned());
    }

    /// Forgets each place in the changes up to now, and answers it with this status.
    pub fn forget_places(&self, status: u16) {
        let mut state = self.state();
        state.log("nowhere", "nothing", What::Changed);
        state.forgot = state.changes.len();
        state.forgets_with = status;
    }

    /// The id of the folder that the candidate sees under this name.
    pub fn id_of(&self, name: &str) -> String {
        let state = self.state();
        let folder = state.folders.iter().find(|one| one.name == name);
        folder.map(|folder| folder.id.clone()).unwrap_or_default()
    }

    /// Adds a folder, in another one or beside the inbox, and returns its id.
    pub fn add_folder(&self, above: Option<&str>, name: &str) -> String {
        self.add(above, name, false)
    }

    /// Adds a folder that shows mail of the others.
    pub fn add_search(&self, name: &str) -> String {
        self.add(None, name, true)
    }

    fn add(&self, above: Option<&str>, name: &str, is_search: bool) -> String {
        let mut state = self.state();
        let id = format!("AQMk-{}", state.folders.len());
        state.folders.push(Directory {
            id: id.clone(),
            above: above.map(str::to_owned),
            name: name.to_owned(),
            is_search,
        });
        id
    }

    pub fn rename(&self, folder: &str, name: &str) {
        let mut state = self.state();
        if let Some(folder) = state.folders.iter_mut().find(|one| one.id == folder) {
            name.clone_into(&mut folder.name);
        }
    }

    /// Puts a mail in a folder, as if it came at `received_at`, and returns its id.
    pub fn deliver(&self, folder: &str, received_at: i64, raw: &[u8]) -> String {
        let mut state = self.state();
        let id = format!("AAMk-{}=", state.delivered);
        state.delivered += 1;
        state.mails.push(Kept {
            id: id.clone(),
            folder: folder.to_owned(),
            received_at,
            raw: raw.to_vec(),
        });
        state.log(folder, &id, What::Came);
        id
    }

    /// Moves a mail as the candidate does by hand, and returns the new id that Microsoft gives it for that.
    pub fn move_to(&self, id: &str, folder: &str) -> Outcome<String> {
        let mut state = self.state();
        let new = format!("AAMk-{}=", state.delivered);
        state.delivered += 1;
        let mail = state.mails.iter_mut().find(|mail| mail.id == id);
        let mail = mail.ok_or("no such mail")?;
        let old = std::mem::replace(&mut mail.folder, folder.to_owned());
        mail.id.clone_from(&new);
        state.log(&old, id, What::Left);
        state.log(folder, &new, What::Came);
        Ok(new)
    }

    /// Moves a mail that keeps its id.
    pub fn slide_to(&self, id: &str, folder: &str) -> Outcome {
        let mut state = self.state();
        let mail = state.mails.iter_mut().find(|mail| mail.id == id);
        folder.clone_into(&mut mail.ok_or("no such mail")?.folder);
        Ok(())
    }

    /// Marks a mail as read.
    pub fn read(&self, id: &str) {
        let mut state = self.state();
        let mail = state.mails.iter().find(|mail| mail.id == id);
        if let Some(folder) = mail.map(|mail| mail.folder.clone()) {
            state.log(&folder, id, What::Changed);
        }
    }

    pub fn delete(&self, id: &str) {
        let mut state = self.state();
        let Some(at) = state.mails.iter().position(|mail| mail.id == id) else {
            return;
        };
        let mail = state.mails.remove(at);
        state.log(&mail.folder, id, What::Left);
    }

    /// Every question to the API since the last call, without the ones for a token.
    pub fn asked(&self) -> Vec<String> {
        std::mem::take(&mut self.state().asked)
    }
}

/// The value that the app's page gives to a name.
fn answered(page: &Url, name: &str) -> Outcome<String> {
    let mut pairs = page.query_pairs();
    let value = pairs.find_map(|(key, value)| (key == name).then(|| value.into_owned()));
    Ok(value.ok_or(format!("the page has no {name}"))?)
}

fn locked(state: &Mutex<State>) -> MutexGuard<'_, State> {
    state.lock().unwrap_or_else(PoisonError::into_inner)
}
