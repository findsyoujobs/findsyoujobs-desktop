use serde_json::{Value, json};

use super::*;
use crate::client::SessionId;
use crate::commands::runtime::FrameId;

const FORM: &str = "https://jobs.example.com/apply";

type Heard = Result<(), serde_json::Error>;

fn begins(traffic: &mut Traffic, id: &str, request: Value) -> Heard {
    let sent = json!({
        "requestId": id,
        "loaderId": "page",
        "documentURL": FORM,
        "request": request,
        "type": "Fetch",
    });
    traffic.begin(serde_json::from_value(sent)?, false);
    Ok(())
}

fn posts(traffic: &mut Traffic, id: &str, to: &str) -> Heard {
    let request = json!({ "url": to, "method": "POST", "hasPostData": true, "postData": "{}" });
    begins(traffic, id, request)
}

/// The document that sent them.
fn page() -> [Document; 1] {
    [Document {
        session: SessionId("session".to_owned()),
        frame: FrameId("frame".to_owned()),
        parent: None,
        loader: LoaderId("page".to_owned()),
    }]
}

fn listening() -> Traffic {
    let mut traffic = Traffic::default();
    traffic.listen();
    traffic
}

/// Each answer has its status, or 0 for a request that failed, and says whether the page has all of it.
#[test]
fn r11_16_1_refused_request_says_nothing_of_the_others() -> Heard {
    let cases: [(&[(u16, bool)], Answered); 11] = [
        (&[], Answered::NoRequest),
        (&[(422, true)], Answered::Refused),
        (&[(400, true), (404, false)], Answered::Refused),
        (&[(200, true), (400, true)], Answered::Whole),
        (&[(400, true), (200, true)], Answered::Whole),
        (&[(200, false), (400, true)], Answered::Unclear),
        (&[(500, true), (400, true)], Answered::Unclear),
        (&[(400, true), (0, false)], Answered::Unclear),
        (&[(408, true)], Answered::Unclear),
        (&[(425, true)], Answered::Unclear),
        (&[(429, true), (200, true)], Answered::Unclear),
    ];
    for (answers, wanted) in cases {
        let mut traffic = listening();
        for (number, &(status, is_whole)) in answers.iter().enumerate() {
            let id = RequestId(number.to_string());
            posts(&mut traffic, &id.0, &format!("{FORM}/{number}"))?;
            assert_eq!(traffic.answers(), Answered::Unclear, "no answer yet");
            traffic.answer(&id, status);
            if is_whole {
                traffic.finish(&id);
            }
        }
        assert_eq!(traffic.answers(), wanted, "{answers:?}");
    }
    Ok(())
}

/// The server takes the form with a 302, and Chrome asks for the page that it names under the same id.
#[test]
fn r11_16_a_form_that_the_server_took_and_sent_on_was_not_refused() -> Heard {
    for (status, wanted) in [(200, Answered::Whole), (404, Answered::Unclear)] {
        let mut traffic = listening();
        let id = RequestId("form".to_owned());
        posts(&mut traffic, &id.0, FORM)?;
        begins(&mut traffic, &id.0, json!({ "url": FORM, "method": "GET" }))?;
        traffic.answer(&id, status);
        traffic.finish(&id);
        assert_eq!((traffic.requests(), traffic.answers()), (1, wanted));
    }
    Ok(())
}

/// Chrome leaves the body of an upload out of its event, so 2 uploads to 1 address look alike.
fn uploads(traffic: &mut Traffic, id: &str, to: &str) -> Heard {
    let request = json!({ "url": to, "method": "POST", "hasPostData": true });
    begins(traffic, id, request)
}

#[test]
fn r11_32_a_file_that_goes_up_again_is_no_poll() -> Heard {
    let mut traffic = listening();
    for id in ["first", "second"] {
        uploads(&mut traffic, id, FORM)?;
        assert!(traffic.uploads(&page()), "{id}");
        assert!(traffic.sent(&page()).is_none(), "{id}");
        traffic.answer(&RequestId(id.to_owned()), 200);
    }
    assert_eq!(traffic.requests(), 2);
    Ok(())
}

/// A server that answers with a 307 makes Chrome send the file again under the same id.
#[test]
fn r11_32_a_file_that_the_server_sends_on_is_1_request() -> Heard {
    let mut traffic = listening();
    for to in [FORM, "https://files.example.com/resumes"] {
        uploads(&mut traffic, "file", to)?;
        assert!(traffic.sent(&page()).is_none(), "{to}");
    }
    traffic.answer(&RequestId("file".to_owned()), 200);
    assert_eq!(traffic.sent(&page()).map(|sent| sent.requests), Some(1));
    Ok(())
}

/// The page may send a file again after a failure. A file before the last one stays lost.
#[test]
fn r11_32_a_file_is_lost_when_its_last_request_failed() -> Heard {
    let cases: [(&[u16], bool); 6] = [
        (&[200], false),
        (&[413], true),
        (&[500], true),
        (&[0], true),
        (&[413, 200], false),
        (&[200, 413], true),
    ];
    for (statuses, is_lost) in cases {
        let mut traffic = Traffic::default();
        traffic.take_file();
        for (number, &status) in statuses.iter().enumerate() {
            let id = number.to_string();
            uploads(&mut traffic, &id, FORM)?;
            traffic.answer(&RequestId(id), status);
            assert!(traffic.upload_took.is_some(), "{statuses:?}");
        }
        assert_eq!(traffic.has_lost_file(), is_lost, "{statuses:?}");
        traffic.take_file();
        uploads(&mut traffic, "another", FORM)?;
        traffic.answer(&RequestId("another".to_owned()), 200);
        assert_eq!(
            traffic.has_lost_file(),
            is_lost,
            "{statuses:?} and another file"
        );
        traffic.take_file();
        assert_eq!(traffic.upload_took, None, "{statuses:?}");
    }
    Ok(())
}
