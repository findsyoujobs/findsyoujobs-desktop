//! The flows as the app sees them: each act the module asks for, and what it makes of the answers.

use std::collections::HashMap;
use std::error::Error;

use findsyoujobs_linkedin::serve;
use findsyoujobs_people::{
    Act, Arrival, Ask, Broke, Fault, Found, FromModule, Meter, Outcome, Person, Request, ToModule,
    Why, channel,
};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

type Test = Result<(), Box<dyn Error>>;

const SITE: &str = "https://site.test";
const NOTE: &str = "Hi Rhea, I would like to get a referral.";

/// The app's side. `shows` holds what each function of the page script reads.
#[derive(Default)]
struct App {
    shows: HashMap<&'static str, Value>,
    /// Where an address leads instead.
    leads: HashMap<&'static str, Result<&'static str, Broke>>,
    broken: HashMap<&'static str, Broke>,
    /// What the page shows from the click on this button on.
    after: HashMap<&'static str, Vec<(&'static str, Value)>>,
    /// How many tries fail first.
    fails: u32,
    log: Vec<String>,
}

fn called(script: &str) -> (&str, &str) {
    let call = script.rsplit("(verbs).").next().unwrap_or_default();
    call.split_once('(').unwrap_or_default()
}

impl App {
    fn new(shows: &[(&'static str, Value)]) -> Self {
        let mut app = Self::default();
        app.shows.extend([
            ("drawn", json!(true)),
            ("results", json!(true)),
            ("inbox", json!(true)),
            ("listed", json!(true)),
            ("said", json!(true)),
        ]);
        app.shows.extend(shows.iter().cloned());
        app
    }

    fn answer(&mut self, act: Act) -> Result<Value, Broke> {
        match act {
            Act::Open { url } => {
                let path = url.replacen(SITE, "", 1);
                self.log.push(format!("open {path}"));
                if self.fails > 0 {
                    self.fails -= 1;
                    return Err(Broke::Status { status: 503 });
                }
                let page = path.split('?').next().unwrap_or_default();
                let to = self.leads.get(page).cloned().unwrap_or(Ok(""))?;
                let url = if to.is_empty() {
                    url
                } else {
                    format!("{SITE}{to}")
                };
                Ok(json!(Arrival { url, status: 200 }))
            }
            Act::Read { script } => {
                let name = called(&script).0;
                Ok(self.shows.get(name).cloned().unwrap_or(json!([])))
            }
            Act::Await { script, .. } => {
                let name = called(&script).0;
                Ok(self.shows.get(name).cloned().unwrap_or(Value::Null))
            }
            Act::Click { find, path } => {
                assert!(path.len() > 20, "the mouse jumped");
                let (name, arguments) = called(&find);
                self.log.push(format!("click {name}({arguments}"));
                let label = arguments.trim_matches(['"', ')']).to_owned();
                for key in [name, label.as_str()] {
                    if let Some(shows) = self.after.remove(key) {
                        self.shows.extend(shows);
                    }
                }
                self.broken
                    .get(name)
                    .map_or(Ok(Value::Null), |broke| Err(broke.clone()))
            }
            Act::Type { keys, .. } => {
                let text: String = keys.iter().map(|key| key.character).collect();
                self.log.push(format!("type {text}"));
                Ok(Value::Null)
            }
            Act::Commit { meters } => {
                self.log.push(format!("commit {meters:?}"));
                self.broken
                    .get("commit")
                    .map_or(Ok(Value::Null), |broke| Err(broke.clone()))
            }
            Act::Spend { meter } => {
                self.log.push(format!("spend {meter:?}"));
                Ok(Value::Null)
            }
            Act::Wheel { .. } | Act::Rest { .. } => Ok(Value::Null),
        }
    }

    async fn run(&mut self, ask: Ask) -> Result<Result<Found, Fault>, Box<dyn Error>> {
        let request = Request {
            origin: SITE.to_owned(),
            ask,
        };
        let request = over_the_wire(&request)?;
        let (mut app, module) = channel();
        let serving = tokio::spawn(serve(request, module));
        let ended = loop {
            let said = app.from_module.recv().await.ok_or("the module left")?;
            match over_the_wire(&said)? {
                FromModule::Browser(act) => {
                    let answer = over_the_wire(&ToModule::Browser(self.answer(act)))?;
                    app.to_module.send(answer).await?;
                }
                FromModule::Progress { .. } => {}
                FromModule::Result(found) => break Ok(found),
                FromModule::Error(fault) => break Err(fault),
            }
        };
        serving.await?;
        Ok(ended)
    }

    /// Where an act stands in the log, and the end of the log when it is not there.
    fn place(&self, start: &str) -> usize {
        let place = self.log.iter().position(|act| act.starts_with(start));
        assert!(place.is_some(), "no {start} in {:#?}", self.log);
        place.unwrap_or(self.log.len())
    }

    fn has(&self, start: &str) -> bool {
        self.log.iter().any(|act| act.starts_with(start))
    }
}

/// Every message is plain data, so the module can move to a program of its own.
fn over_the_wire<T: Serialize + DeserializeOwned>(message: &T) -> serde_json::Result<T> {
    serde_json::from_str(&serde_json::to_string(message)?)
}

fn rhea() -> Person {
    Person {
        handle: "rhea-n".to_owned(),
        name: "Rhea N.".to_owned(),
    }
}

fn profile(degree: u8, is_invited: bool) -> (&'static str, Value) {
    (
        "profile",
        json!({ "name": "Rhea N.", "degree": degree, "is_invited": is_invited }),
    )
}

fn form(asks_for_email: bool, text: &str) -> (&'static str, Value) {
    (
        "form",
        json!({ "text": text, "asks_for_email": asks_for_email, "can_send": !asks_for_email, "can_note": true }),
    )
}

fn invite(note: Option<&str>) -> Ask {
    Ask::Invite {
        person: rhea(),
        note: note.map(str::to_owned),
    }
}

fn outcome(ended: Result<Found, Fault>) -> Result<Outcome, String> {
    match ended {
        Ok(Found::Settled { outcome, rest_ms }) => {
            assert!((30_000..=900_000).contains(&rest_ms), "{rest_ms}");
            Ok(outcome)
        }
        ended => Err(format!("{ended:?}")),
    }
}

#[tokio::test]
async fn an_invite_with_a_note_is_counted_before_the_click_and_settled_on_the_sent_list() -> Test {
    let mut app = App::new(&[
        profile(2, false),
        ("invite", json!([null])),
        form(false, "Add a note?"),
    ]);
    app.after
        .insert("Send", vec![("invited", json!(["someone", "Rhea-N"]))]);
    let ended = app.run(invite(Some(NOTE))).await?;
    assert_eq!(outcome(ended)?, Outcome::Sent);
    let commit = app.place("commit [Invites, Notes]");
    assert!(
        commit < app.place("click invite(\"Rhea N.\")"),
        "{:#?}",
        app.log
    );
    assert!(app.place("click button(\"Add a note\")") < app.place(&format!("type {NOTE}")));
    assert!(
        app.place("click button(\"Send\")") < app.place("open /mynetwork/invitation-manager/sent/")
    );
    Ok(())
}

#[tokio::test]
async fn an_invite_that_hides_in_the_menu_goes_out_bare() -> Test {
    let mut app = App::new(&[profile(3, false), form(false, "Add a note?")]);
    app.after
        .insert("more", vec![("inviteInMenu", json!([null]))]);
    app.after
        .insert("Send without a note", vec![("invited", json!(["rhea-n"]))]);
    assert_eq!(outcome(app.run(invite(None)).await?)?, Outcome::Sent);
    assert!(app.place("click more(") < app.place("commit [Invites]"));
    assert!(app.place("commit [Invites]") < app.place("click inviteInMenu(\"Rhea N.\")"));
    Ok(())
}

#[tokio::test]
async fn a_person_who_can_get_no_invite_costs_none() -> Test {
    for (shows, why) in [
        (profile(2, true), Why::AlreadyInvited),
        (profile(1, false), Why::AlreadyConnected),
        (profile(3, false), Why::NoInvite),
    ] {
        let mut app = App::new(&[shows]);
        assert_eq!(
            outcome(app.run(invite(None)).await?)?,
            Outcome::NotSent { why }
        );
        assert!(!app.has("commit"), "{:#?}", app.log);
    }
    Ok(())
}

#[tokio::test]
async fn a_form_that_asks_for_an_email_sends_nothing() -> Test {
    let mut app = App::new(&[
        profile(2, false),
        ("invite", json!([null])),
        form(
            true,
            "To verify this member knows you, please enter their email",
        ),
    ]);
    let why = Why::AsksForEmail;
    assert_eq!(
        outcome(app.run(invite(Some(NOTE))).await?)?,
        Outcome::NotSent { why }
    );
    assert!(!app.has("click button"), "{:#?}", app.log);
    Ok(())
}

#[tokio::test]
async fn an_app_that_allows_no_send_stops_the_module_before_any_button() -> Test {
    let mut app = App::new(&[
        profile(2, false),
        ("invite", json!([null])),
        form(false, "Add a note?"),
    ]);
    let detail = "no invite is left".to_owned();
    app.broken.insert(
        "commit",
        Broke::Refused {
            detail: detail.clone(),
        },
    );
    assert_eq!(app.run(invite(None)).await?, Err(Fault::Refused { detail }));
    assert!(!app.has("click"), "{:#?}", app.log);
    Ok(())
}

#[tokio::test]
async fn an_invite_whose_last_click_broke_is_settled_by_reading() -> Test {
    for (listed, expected) in [
        (json!(["rhea-n"]), Outcome::Sent),
        (json!([]), Outcome::NotSent { why: Why::NotThere }),
    ] {
        let mut app = App::new(&[
            profile(2, false),
            ("invite", json!([null])),
            form(false, ""),
            ("invited", listed),
        ]);
        app.broken.insert(
            "button",
            Broke::Lost {
                detail: "the tab closed".to_owned(),
            },
        );
        assert_eq!(outcome(app.run(invite(None)).await?)?, expected);
        let clicks = app
            .log
            .iter()
            .filter(|act| act.starts_with("click button"))
            .count();
        assert_eq!(clicks, 1, "{:#?}", app.log);
    }
    Ok(())
}

#[tokio::test]
async fn the_sites_own_limit_ends_an_invite_with_the_time_it_names() -> Test {
    let text = "You've reached the weekly invitation limit. Try again in 1 week.";
    let mut app = App::new(&[
        profile(2, false),
        ("invite", json!([null])),
        form(false, text),
    ]);
    let for_ms = Some(7 * 24 * 60 * 60 * 1_000);
    assert_eq!(
        app.run(invite(None)).await?,
        Err(Fault::LimitReached { for_ms })
    );
    Ok(())
}

#[tokio::test]
async fn a_message_goes_to_a_connection_once_the_chat_names_them() -> Test {
    let text = "Hi Rhea, thanks for connecting.\nI would like to get a referral.";
    let flat = "Hi Rhea, thanks for connecting. I would like to get a referral.";
    let mut app = App::new(&[
        profile(1, false),
        ("chats", json!([null])),
        ("box", json!({ "head": "Rhea N. Active now", "text": "" })),
    ]);
    app.after.insert("chats", vec![("chats", json!([]))]);
    app.after.insert(
        "send",
        vec![("lines", json!([{ "from": "Asha", "text": flat }]))],
    );
    let ask = Ask::Message {
        person: rhea(),
        text: text.to_owned(),
    };
    assert_eq!(outcome(app.run(ask).await?)?, Outcome::Sent);
    assert!(app.place("click chats(") < app.place("commit [Messages]"));
    assert!(app.place("commit [Messages]") < app.place("click message(\"Rhea N.\")"));
    assert!(app.place(&format!("type {flat}")) < app.place("click send("));
    Ok(())
}

#[tokio::test]
async fn a_message_never_goes_into_a_chat_with_someone_else() -> Test {
    let mut app = App::new(&[
        profile(1, false),
        ("box", json!({ "head": "Dev P.", "text": "" })),
    ]);
    let ask = Ask::Message {
        person: rhea(),
        text: "Hi".to_owned(),
    };
    assert!(matches!(
        app.run(ask).await?,
        Err(Fault::PageChanged { .. })
    ));
    assert!(!app.has("type"), "{:#?}", app.log);
    Ok(())
}

#[tokio::test]
async fn a_message_leaves_a_draft_and_a_stranger_alone() -> Test {
    let draft = ("box", json!({ "head": "Rhea N.", "text": "my own words" }));
    for (degree, why) in [(1, Why::DraftInTheWay), (2, Why::NotConnected)] {
        let mut app = App::new(&[profile(degree, false), draft.clone()]);
        let ask = Ask::Message {
            person: rhea(),
            text: "Hi".to_owned(),
        };
        assert_eq!(outcome(app.run(ask).await?)?, Outcome::NotSent { why });
        assert!(!app.has("type"), "{:#?}", app.log);
    }
    Ok(())
}

#[tokio::test]
async fn a_message_in_doubt_is_looked_up_in_its_thread() -> Test {
    let talk = json!([{ "name": "Rhea N.", "last": "Hi", "is_ours": true }]);
    let heads = json!({ "head": "Rhea N.", "text": "" });
    let not_there = Outcome::NotSent { why: Why::NotThere };
    for (talks, lines, expected) in [
        (
            talk.clone(),
            json!([{ "from": "Asha", "text": "Hi there" }, { "from": "Rhea N.", "text": "Sure" }]),
            Outcome::Sent,
        ),
        (
            talk,
            json!([{ "from": "Rhea N.", "text": "Sure" }]),
            not_there.clone(),
        ),
        (json!([]), json!([]), not_there),
    ] {
        let mut app = App::new(&[("talks", talks), ("lines", lines), ("box", heads.clone())]);
        let ask = Ask::IsMessaged {
            person: rhea(),
            text: "Hi  there".to_owned(),
        };
        assert_eq!(outcome(app.run(ask).await?)?, expected);
        assert!(!app.has("commit") && !app.has("type"), "{:#?}", app.log);
    }
    Ok(())
}

const CANNED: &str =
    "/search/results/people/?currentCompany=%5B%221441%22%5D&origin=FACETED_SEARCH";

fn at_northwind(roles: &[&str], page: u32) -> Ask {
    Ask::People {
        company: "northwind-robotics".to_owned(),
        roles: roles.iter().map(|role| (*role).to_owned()).collect(),
        page,
    }
}

fn on_the_company_page() -> App {
    App::new(&[("staff", json!("[\"1441\"]")), ("ofCompany", json!(true))])
}

#[tokio::test]
async fn people_come_from_the_company_itself_and_never_from_a_name_in_a_headline() -> Test {
    let card = json!([{ "person": { "handle": "a", "name": "A" }, "degree": 2, "headline": "Staff Engineer", "place": "", "is_invited": false }]);
    let mut app = on_the_company_page();
    app.shows.insert("cards", card);
    let Ok(Found::People { people }) = app.run(at_northwind(&["engineer", ""], 2)).await? else {
        return Err("no people".into());
    };
    assert_eq!(people[0].person.handle, "a");
    let search = format!("open {CANNED}&keywords=engineer&page=2");
    assert_eq!(
        app.log,
        [
            "open /company/northwind-robotics/",
            "spend Searches",
            search.as_str()
        ]
    );
    Ok(())
}

#[tokio::test]
async fn with_nobody_of_a_role_the_search_takes_anybody_at_the_company() -> Test {
    let mut app = on_the_company_page();
    app.shows.insert("results", json!(false));
    let people = Vec::new();
    assert_eq!(
        app.run(at_northwind(&["engineer", ""], 1)).await?,
        Ok(Found::People { people })
    );
    let search = format!("open {CANNED}&keywords=engineer");
    let anybody = format!("open {CANNED}");
    assert_eq!(
        app.log[1..],
        [
            "spend Searches",
            search.as_str(),
            "spend Searches",
            anybody.as_str()
        ]
    );
    Ok(())
}

#[tokio::test]
async fn a_search_that_left_the_company_gives_nobody() -> Test {
    for (gone, wanted) in [
        ("staff", "the people of the company"),
        ("ofCompany", "ofCompany"),
    ] {
        let mut app = on_the_company_page();
        app.shows.remove(gone);
        let wanted = wanted.to_owned();
        assert_eq!(
            app.run(at_northwind(&[""], 1)).await?,
            Err(Fault::PageChanged { wanted })
        );
    }
    Ok(())
}

#[tokio::test]
async fn a_list_that_the_app_cannot_read_is_a_changed_page_and_never_an_empty_one() -> Test {
    let unread = json!([{ "person": { "handle": "a", "name": "A" }, "degree": 2, "headline": "", "place": "", "is_invited": false }]);
    let changed = |wanted: &str| Fault::PageChanged {
        wanted: wanted.to_owned(),
    };
    let mut app = on_the_company_page();
    assert_eq!(
        app.run(at_northwind(&[""], 1)).await?,
        Err(changed("cards"))
    );
    app.shows.insert("cards", unread);
    assert_eq!(
        app.run(at_northwind(&[""], 1)).await?,
        Err(changed("a headline"))
    );
    let name = "Northwind Robotics".to_owned();
    assert_eq!(
        app.run(Ask::Companies { name: name.clone() }).await?,
        Err(changed("companies"))
    );
    let mut nobody = App::new(&[("results", json!(false))]);
    let companies = Vec::new();
    assert_eq!(
        nobody.run(Ask::Companies { name }).await?,
        Ok(Found::Companies { companies })
    );
    Ok(())
}

#[tokio::test]
async fn a_page_that_asks_for_a_sign_in_ends_every_flow() -> Test {
    for (to, fault) in [
        ("/authwall?x=1", Fault::SignedOut),
        ("/checkpoint/challenge/x", Fault::Checkpoint),
    ] {
        let mut app = App::new(&[]);
        app.leads.insert("/feed/", Ok(to));
        assert_eq!(app.run(Ask::Session).await?, Err(fault));
    }
    Ok(())
}

#[tokio::test]
async fn a_busy_site_gets_3_tries_and_a_throttle_gets_none() -> Test {
    let mut app = App::new(&[("me", json!({ "name": "Asha Raman" }))]);
    app.fails = 2;
    assert_eq!(
        app.run(Ask::Session).await?,
        Ok(Found::Session {
            name: "Asha Raman".to_owned()
        })
    );
    app.fails = 3;
    app.log.clear();
    assert!(matches!(
        app.run(Ask::Session).await?,
        Err(Fault::Transient { .. })
    ));
    assert_eq!(app.log.len(), 3, "{:#?}", app.log);
    app.leads
        .insert("/feed/", Err(Broke::Status { status: 999 }));
    app.log.clear();
    assert_eq!(app.run(Ask::Session).await?, Err(Fault::Throttled));
    assert_eq!(app.log.len(), 1, "{:#?}", app.log);
    Ok(())
}

#[tokio::test]
async fn a_button_that_is_gone_is_the_wall_that_took_its_place_or_a_changed_page() -> Test {
    let restricted = Fault::Restricted {
        for_ms: None,
        is_final: false,
    };
    let changed = Fault::PageChanged {
        wanted: "more".to_owned(),
    };
    let warning = json!(["We restricted your account"]);
    for (warnings, fault) in [(warning, restricted), (json!([]), changed)] {
        let mut app = App::new(&[profile(3, false)]);
        app.after.insert("more", vec![("warnings", warnings)]);
        let detail = "more".to_owned();
        app.broken.insert("more", Broke::NoTarget { detail });
        assert_eq!(app.run(invite(None)).await?, Err(fault));
    }
    Ok(())
}

#[tokio::test]
async fn a_cancel_ends_the_request_at_its_next_act() -> Test {
    let (mut app, module) = channel();
    let request = Request {
        origin: SITE.to_owned(),
        ask: Ask::Inbox,
    };
    let serving = tokio::spawn(serve(request, module));
    let first = app.from_module.recv().await;
    assert!(
        matches!(first, Some(FromModule::Browser(Act::Open { .. }))),
        "{first:?}"
    );
    app.to_module.send(ToModule::Cancel).await?;
    assert_eq!(
        app.from_module.recv().await,
        Some(FromModule::Error(Fault::Cancelled))
    );
    serving.await?;
    Ok(())
}

#[test]
fn the_app_counts_in_general_words() {
    assert_eq!(
        json!([Meter::Invites, Meter::JobPages]),
        json!(["invites", "job_pages"])
    );
}
