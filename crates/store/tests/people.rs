use std::error::Error;

use findsyoujobs_store::applications;
use findsyoujobs_store::jobs::{self, ManualJob};
use findsyoujobs_store::ops::{self, RequestedBy, State, Subject};
use findsyoujobs_store::people::{
    self, Answer, Ask, AskKind, AskState, Found, NotAsked, Referrer, Role,
};
use findsyoujobs_store::{MIGRATIONS, add_functions};
use rusqlite::Connection;
use serde_json::Value;

type Outcome<T = ()> = Result<T, Box<dyn Error>>;

const DAY: i64 = 24 * 60 * 60 * 1_000;
const NOW: i64 = 100 * DAY;
const NOTE: &str = "Hi Rhea, I would like to get a referral.";

struct Rig {
    db: Connection,
    application: String,
}

impl Rig {
    fn new() -> Outcome<Self> {
        let db = Connection::open_in_memory()?;
        add_functions(&db)?;
        db.execute_batch(&MIGRATIONS.concat())?;
        db.execute_batch("PRAGMA foreign_keys = ON")?;
        let application = application(&db, "Kelpie Pay")?;
        people::want(&db, &application, NOW)?;
        Ok(Self { db, application })
    }

    fn find(&self, handle: &str, degree: u8) -> Outcome<String> {
        people::found(&self.db, &self.application, &[person(handle, degree)], NOW)?;
        let mut people = people::people(&self.db)?.into_iter();
        let found = people.find(|person| person.handle == handle);
        Ok(found.ok_or("nobody has this handle")?.contact_id)
    }

    fn queue(&self, contact: &str, kind: AskKind, text: &str) -> Outcome<bool> {
        let queued = people::queue(&self.db, &self.application, contact, kind, text, NOW)?;
        Ok(queued)
    }

    fn only_ask(&self) -> Outcome<Ask> {
        let mut asks = people::asks(&self.db)?;
        assert_eq!(asks.len(), 1);
        Ok(asks.pop().ok_or("no ask")?)
    }

    fn spent(&self) -> Outcome<Vec<String>> {
        let spends = people::spends(&self.db, NOW)?;
        Ok(spends.into_iter().map(|spend| spend.meter).collect())
    }
}

fn application(db: &Connection, company: &str) -> Outcome<String> {
    let job = ManualJob {
        canonical_url: Some(format!("https://jobs.example/{company}")),
        content_hash: None,
        fingerprint: None,
        title: "Engineer".to_owned(),
        company: company.to_owned(),
        description: String::new(),
        search_text: String::new(),
        role_key: None,
    };
    let job = jobs::find_or_insert(db, &job, 1)?;
    Ok(applications::start(db, &job, RequestedBy::User, 1)?.ok_or("no application")?)
}

fn person(handle: &str, degree: u8) -> Found {
    Found {
        handle: handle.to_owned(),
        name: "Rhea N.".to_owned(),
        headline: "Staff Engineer at Kelpie Pay".to_owned(),
        place: "Pune".to_owned(),
        degree: Some(degree),
        role: Role::Peer,
        is_invited: false,
    }
}

#[test]
fn a_person_gets_1_invite_and_1_message_whatever_the_application() -> Outcome {
    let rig = Rig::new()?;
    let contact = rig.find("rhea", 2)?;
    assert!(rig.queue(&contact, AskKind::Invite, NOTE)?);
    assert!(!rig.queue(&contact, AskKind::Invite, "")?);
    let other = application(&rig.db, "Tideline")?;
    people::want(&rig.db, &other, NOW)?;
    assert!(!people::queue(
        &rig.db,
        &other,
        &contact,
        AskKind::Invite,
        NOTE,
        NOW
    )?);
    assert!(rig.queue(&contact, AskKind::Message, "Hi")?);
    Ok(())
}

#[test]
fn an_ask_that_is_out_never_goes_out_again() -> Outcome {
    let rig = Rig::new()?;
    let contact = rig.find("rhea", 2)?;
    rig.queue(&contact, AskKind::Invite, NOTE)?;
    let ask = rig.only_ask()?;
    assert!(people::sending(
        &rig.db,
        &ask.id,
        &["invites", "notes"],
        NOW
    )?);
    assert_eq!(rig.spent()?, ["invites", "notes"]);
    assert!(!people::sending(&rig.db, &ask.id, &["invites"], NOW)?);
    assert!(!people::stop(&rig.db, &ask.id, NOW)?);
    assert_eq!(rig.spent()?.len(), 2);
    for (read, state) in [
        (1, AskState::Sending),
        (2, AskState::Sending),
        (3, AskState::Unconfirmed),
    ] {
        let now_is = people::read_again(&rig.db, &ask.id, NOW + read, 3, NOW)?;
        assert_eq!(now_is, Some(state), "read {read}");
    }
    assert!(!rig.queue(&contact, AskKind::Invite, NOTE)?);
    assert_eq!(rig.spent()?.len(), 2);
    Ok(())
}

#[test]
fn what_never_went_out_is_given_back_and_can_be_asked_again() -> Outcome {
    let rig = Rig::new()?;
    let contact = rig.find("rhea", 2)?;
    rig.queue(&contact, AskKind::Invite, NOTE)?;
    let ask = rig.only_ask()?;
    people::sending(&rig.db, &ask.id, &["invites"], NOW)?;
    people::spent_notes(&rig.db, &ask.id, 3)?;
    assert_eq!(rig.only_ask()?.spent_notes, Some(3));
    people::put_back(&rig.db, &ask.id, NOW + DAY)?;
    let back = rig.only_ask()?;
    assert_eq!((back.state, back.due_at), (AskState::Queued, NOW + DAY));
    assert_eq!(back.spent_notes, None);
    assert!(rig.spent()?.is_empty());
    people::sending(&rig.db, &ask.id, &["invites"], NOW)?;
    people::spent_notes(&rig.db, &ask.id, 3)?;
    people::not_sent(&rig.db, &ask.id, NotAsked::PersonGone, NOW)?;
    let ended = rig.only_ask()?;
    assert_eq!(ended.state, AskState::NotSent);
    assert_eq!(ended.spent_notes, None);
    assert_eq!(ended.why, Some(NotAsked::PersonGone));
    let word = "SELECT why FROM referral_asks WHERE id = ?1";
    let word: String = rig.db.query_row(word, [&ask.id], |row| row.get(0))?;
    assert_eq!(word, "person_gone");
    assert!(rig.spent()?.is_empty());
    assert!(rig.queue(&contact, AskKind::Invite, "")?);
    Ok(())
}

#[test]
fn a_sent_invite_has_no_words_when_no_note_was_counted_for_it() -> Outcome {
    for (kind, meters, text) in [
        (AskKind::Invite, &["invites"][..], ""),
        (AskKind::Invite, &["invites", "notes"], NOTE),
        (AskKind::Message, &["messages"], NOTE),
    ] {
        let rig = Rig::new()?;
        let contact = rig.find("rhea", 2)?;
        rig.queue(&contact, kind, NOTE)?;
        let ask = rig.only_ask()?;
        people::sending(&rig.db, &ask.id, meters, NOW)?;
        people::sent(&rig.db, &ask.id, NOW)?;
        assert_eq!(rig.only_ask()?.text, text, "{meters:?}");
    }
    Ok(())
}

#[test]
fn an_invite_that_settles_after_40_days_still_knows_that_its_note_went_out() -> Outcome {
    let rig = Rig::new()?;
    let contact = rig.find("rhea", 2)?;
    rig.queue(&contact, AskKind::Invite, NOTE)?;
    let ask = rig.only_ask()?;
    people::sending(&rig.db, &ask.id, &["invites", "notes"], NOW)?;
    let later = NOW + 40 * DAY;
    people::spend(&rig.db, "profiles", None, later)?;
    people::sent(&rig.db, &ask.id, later)?;
    assert_eq!(rig.only_ask()?.text, NOTE);
    people::spend(&rig.db, "profiles", None, later)?;
    let kept: i64 = rig
        .db
        .query_row("SELECT count(*) FROM people_spends", [], |row| row.get(0))?;
    assert_eq!(kept, 2, "a settled ask keeps its old counts");
    Ok(())
}

#[test]
fn a_person_the_candidate_never_wants_asked_gets_nothing_more() -> Outcome {
    let rig = Rig::new()?;
    let contact = rig.find("rhea", 2)?;
    rig.queue(&contact, AskKind::Invite, NOTE)?;
    people::never_ask(&rig.db, &contact, NOW)?;
    assert_eq!(rig.only_ask()?.state, AskState::Cancelled);
    assert!(!rig.queue(&contact, AskKind::Message, "Hi")?);
    Ok(())
}

#[test]
fn an_ask_outlives_the_wait_and_a_stop_ends_only_what_did_not_go_out() -> Outcome {
    let rig = Rig::new()?;
    for (handle, goes_out) in [("rhea", true), ("dev", false)] {
        let contact = rig.find(handle, 2)?;
        rig.queue(&contact, AskKind::Invite, NOTE)?;
        if goes_out {
            let ask = rig.only_ask()?;
            people::sending(&rig.db, &ask.id, &["invites"], NOW)?;
            people::sent(&rig.db, &ask.id, NOW)?;
        }
    }
    let states =
        || -> Outcome<Vec<_>> { Ok(people::asks(&rig.db)?.iter().map(|ask| ask.state).collect()) };
    people::end(&rig.db, &rig.application, NOW + DAY)?;
    assert_eq!(states()?, [AskState::Sent, AskState::Queued]);
    assert_eq!(people::stop_all(&rig.db, &rig.application, NOW + DAY)?, 1);
    assert_eq!(states()?, [AskState::Sent, AskState::Cancelled]);
    let [referral] = &people::referrals(&rig.db)?[..] else {
        return Err("not 1 referral".into());
    };
    assert_eq!(referral.ended_at, Some(NOW + DAY));
    Ok(())
}

#[test]
fn an_accept_counts_only_for_a_person_the_app_invited() -> Outcome {
    let rig = Rig::new()?;
    let contact = rig.find("rhea", 2)?;
    rig.find("dev", 2)?;
    rig.queue(&contact, AskKind::Invite, NOTE)?;
    let ask = rig.only_ask()?;
    people::sending(&rig.db, &ask.id, &["invites"], NOW)?;
    people::sent(&rig.db, &ask.id, NOW)?;
    let handles = ["Rhea", "dev", "a-stranger"].map(str::to_owned);
    assert_eq!(people::accepted(&rig.db, &handles, NOW + 1)?, 1);
    assert_eq!(people::accepted(&rig.db, &handles, NOW + 2)?, 0);
    let people = people::people(&rig.db)?;
    let accepted: Vec<_> = people
        .iter()
        .map(|person| (person.handle.as_str(), person.accepted_at, person.degree))
        .collect();
    assert!(accepted.contains(&("rhea", Some(NOW + 1), Some(1))));
    assert!(accepted.contains(&("dev", None, Some(2))));
    Ok(())
}

#[test]
fn an_invite_nobody_took_for_60_days_puts_the_person_away() -> Outcome {
    let rig = Rig::new()?;
    let contact = rig.find("rhea", 2)?;
    rig.queue(&contact, AskKind::Invite, NOTE)?;
    let ask = rig.only_ask()?;
    people::sending(&rig.db, &ask.id, &["invites"], NOW)?;
    people::sent(&rig.db, &ask.id, NOW)?;
    let later = NOW + 60 * DAY;
    assert_eq!(people::archive_stale(&rig.db, NOW - 1, later)?, 0);
    assert_eq!(people::archive_stale(&rig.db, NOW, later)?, 1);
    assert_eq!(people::archive_stale(&rig.db, NOW, later)?, 0);
    Ok(())
}

#[test]
fn a_reply_is_kept_once_and_labelled_once() -> Outcome {
    let rig = Rig::new()?;
    let contact = rig.find("rhea", 1)?;
    assert!(people::reply(
        &rig.db,
        &contact,
        "Sure, send me the link",
        NOW
    )?);
    assert!(!people::reply(
        &rig.db,
        &contact,
        "Sure, send me the link",
        NOW
    )?);
    assert!(people::reply(
        &rig.db,
        &contact,
        "Done, I referred you",
        NOW + 1
    )?);
    let replies = people::replies(&rig.db)?;
    assert!(replies.iter().all(|reply| reply.answer.is_none()));
    people::answer(&rig.db, &replies[0].id, Answer::Other)?;
    people::answer(&rig.db, &replies[1].id, Answer::Yes)?;
    people::answer(&rig.db, &replies[1].id, Answer::No)?;
    let answers: Vec<_> = people::replies(&rig.db)?
        .iter()
        .map(|reply| reply.answer)
        .collect();
    assert_eq!(answers, [Some(Answer::Other), Some(Answer::Yes)]);
    Ok(())
}

#[test]
fn r12_23_each_labelled_reply_belongs_to_the_application_that_asked() -> Outcome {
    let rig = Rig::new()?;
    let rhea = rig.find("rhea", 2)?;
    let dev = rig.find("dev", 2)?;
    let never_asked = rig.find("ada", 2)?;
    rig.queue(&rhea, AskKind::Invite, NOTE)?;
    rig.queue(&dev, AskKind::Invite, NOTE)?;
    for ask in people::asks(&rig.db)? {
        people::sending(&rig.db, &ask.id, &["invites"], NOW)?;
        people::sent(&rig.db, &ask.id, NOW)?;
    }
    let said = [
        (&rhea, "Can you send me the job link?", Answer::Other),
        (&rhea, "Done, I referred you", Answer::Yes),
        (&dev, "Happy to refer you", Answer::Yes),
        (&never_asked, "Hello", Answer::Other),
    ];
    for (after, (contact, quote, _)) in (1..).zip(&said) {
        people::reply(&rig.db, contact, quote, NOW + after)?;
    }
    assert!(people::heard(&rig.db, &rig.application)?.is_empty());
    for (reply, (_, _, answer)) in people::replies(&rig.db)?.iter().zip(said) {
        people::answer(&rig.db, &reply.id, answer)?;
    }
    let heard = people::heard(&rig.db, &rig.application)?;
    let rows: Vec<_> = heard
        .iter()
        .map(|one| (one.quote.as_str(), one.answer, one.read_at))
        .collect();
    assert_eq!(
        rows,
        [
            ("Happy to refer you", Answer::Yes, NOW + 3),
            ("Done, I referred you", Answer::Yes, NOW + 2),
            ("Can you send me the job link?", Answer::Other, NOW + 1),
        ]
    );
    let other = application(&rig.db, "Tideline")?;
    assert!(people::heard(&rig.db, &other)?.is_empty());
    Ok(())
}

#[test]
fn a_spend_counts_for_31_days() -> Outcome {
    let rig = Rig::new()?;
    people::spend(&rig.db, "searches", None, NOW)?;
    let last = NOW + 31 * DAY - 1;
    assert_eq!(people::spends(&rig.db, last)?.len(), 1);
    assert!(people::spends(&rig.db, last + 1)?.is_empty());
    Ok(())
}

#[test]
fn the_same_search_again_finds_nobody_new() -> Outcome {
    let rig = Rig::new()?;
    let page = [person("rhea", 2), person("dev", 3)];
    assert_eq!(people::found(&rig.db, &rig.application, &page, NOW)?, 2);
    let mut again = page.to_vec();
    again[0].headline = "Principal Engineer at Kelpie Pay".to_owned();
    assert_eq!(people::found(&rig.db, &rig.application, &again, NOW)?, 0);
    let headlines: Vec<_> = people::people(&rig.db)?
        .into_iter()
        .map(|person| person.headline)
        .collect();
    assert!(headlines.contains(&"Principal Engineer at Kelpie Pay".to_owned()));
    let referrals = people::referrals(&rig.db)?;
    assert_eq!(referrals[0].next_page, 3);
    Ok(())
}

#[test]
fn the_last_operation_of_a_kind_says_when_an_application_was_tried() -> Outcome {
    let rig = Rig::new()?;
    let operation = |id: &str, state: State| -> Outcome {
        ops::enqueue(
            &rig.db,
            &ops::New {
                id: id.to_owned(),
                kind: "people_find".to_owned(),
                subject: Subject {
                    application_id: Some(rig.application.clone()),
                    ..Subject::default()
                },
                requested_by: RequestedBy::App,
                input: Value::Null,
                batch_id: None,
                parent_id: None,
                retry_of: None,
                created_at: NOW,
            },
        )?;
        if state == State::Failed {
            ops::claim(&rig.db, id, NOW)?;
            let end = ops::End::Failed {
                code: "network".to_owned(),
                detail: String::new(),
            };
            ops::end(&rig.db, id, State::Running, &end, NOW + 5, 5)?;
        }
        Ok(())
    };
    assert!(people::tries(&rig.db, "people_find")?.is_empty());
    operation("a", State::Failed)?;
    let [failed] = &people::tries(&rig.db, "people_find")?[..] else {
        return Err("not 1 try".into());
    };
    assert_eq!(
        (failed.state, failed.ended_at),
        (State::Failed, Some(NOW + 5))
    );
    assert_eq!(failed.error_code.as_deref(), Some("network"));
    operation("b", State::Queued)?;
    let [queued] = &people::tries(&rig.db, "people_find")?[..] else {
        return Err("not 1 try".into());
    };
    assert_eq!((queued.state, queued.ended_at), (State::Queued, None));
    Ok(())
}

#[test]
fn r11_38_a_form_names_who_allowed_it_or_else_the_first_who_said_yes_and_took_nothing_back()
-> Outcome {
    let rig = Rig::new()?;
    let named = |application: &str| {
        let found = people::referred_by(&rig.db, application)?;
        Ok::<_, Box<dyn Error>>(found.map(|one| (one.name, one.contact)))
    };
    let mut asked = Vec::new();
    for name in ["Dev P.", "Rhea N."] {
        let found = Found {
            name: name.to_owned(),
            ..person(name, 2)
        };
        people::found(&rig.db, &rig.application, &[found], NOW)?;
        let mut all = people::people(&rig.db)?.into_iter();
        let one = all.find(|one| one.handle == name).ok_or("nobody")?;
        rig.queue(&one.contact_id, AskKind::Invite, NOTE)?;
        asked.push(one.contact_id);
    }
    let says = |contact: &str, quote: &str, answer: Answer, at: i64| {
        people::reply(&rig.db, contact, quote, at)?;
        let mut all = people::replies(&rig.db)?.into_iter();
        let reply = all.find(|one| one.quote == quote).ok_or("no reply")?;
        Ok::<_, Box<dyn Error>>(people::answer(&rig.db, &reply.id, answer)?)
    };
    says(&asked[0], "Yes, before any ask", Answer::Yes, NOW + 1)?;
    assert_eq!(named(&rig.application)?, None, "nothing went out");
    for ask in people::asks(&rig.db)? {
        people::sending(&rig.db, &ask.id, &["invites"], NOW)?;
        people::sent(&rig.db, &ask.id, NOW)?;
    }
    says(&asked[1], "Which role?", Answer::Other, NOW + 2)?;
    says(&asked[1], "Happy to refer you", Answer::Yes, NOW + 3)?;
    let by = |name: &str, contact: &str| Some((name.to_owned(), contact.to_owned()));
    assert_eq!(named(&rig.application)?, by("Dev P.", ""));
    says(&asked[0], "Sorry, I can't after all", Answer::No, NOW + 4)?;
    assert_eq!(named(&rig.application)?, by("Rhea N.", ""));
    says(&asked[1], "It is done", Answer::Other, NOW + 5)?;
    assert_eq!(named(&rig.application)?, by("Rhea N.", ""));

    let job = applications::get(&rig.db, &rig.application)?;
    let job = job.ok_or("no application")?.0.job_id;
    let mut mira = Referrer {
        name: "Mira K.".to_owned(),
        contact: "mira@example.com".to_owned(),
        may_name: false,
    };
    people::set_referrer(&rig.db, &job, Some(&mira))?;
    assert_eq!(named(&rig.application)?, by("Rhea N.", ""), "not allowed");
    mira.may_name = true;
    people::set_referrer(&rig.db, &job, Some(&mira))?;
    assert_eq!(people::referrer(&rig.db, &job)?, Some(mira));
    assert_eq!(named(&rig.application)?, by("Mira K.", "mira@example.com"));
    let other = application(&rig.db, "Tideline")?;
    assert_eq!(named(&other)?, None, "another job got the name");
    people::set_referrer(&rig.db, &job, None)?;
    assert_eq!(people::referrer(&rig.db, &job)?, None);
    assert_eq!(named(&rig.application)?, by("Rhea N.", ""));
    Ok(())
}
