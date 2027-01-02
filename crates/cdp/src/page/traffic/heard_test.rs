use serde_json::{Value, json};

use super::*;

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
