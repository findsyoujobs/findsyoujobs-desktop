//! What the Chrome of a test run holds back, on forms that employers' own sites served
//! (`fixtures/apply/PROVENANCE.md`). The recordings leave out the scripts, and no site was seen to ask in most
//! of these ways, so a script of ours asks on the recording.

use findsyoujobs_core::browser::{HeldBack, Jar, Page, Tab};
use findsyoujobs_core::clock::Deadline;
use findsyoujobs_fake_llm::{FakeLlm, Received, Reply};
use serde_json::{Value, json};

use crate::rig::{Outcome, Rig, click, read};
use crate::server::{Request, Server, reply};
use crate::waits::{Failure, MINUTE, within};

const PAGE: [(&str, &str); 1] = [("Content-Type", "text/html; charset=utf-8")];
const SCRIPT: [(&str, &str); 1] = [("Content-Type", "text/javascript")];
const FORM: &str = "/the-form";
const EMAIL: &str = "Asha@X.io";
const PAY: &str = "INR 2,500,000";
/// It holds the email, and its Submit sends the answers in the body of a POST.
const WPFORMS: &str = include_str!("../../../../fixtures/apply/wpforms-1-consent-ticked.html");
const WPFORMS_SENDS: &str = "/templates/direct-deposit-authorization-form-template/";
const NICE: &str = include_str!("../../../../fixtures/apply/greenhouse-zero-answer.html");
/// The same form as the page of a frame, and a script of ours that tells the page above what it could
/// connect with.
const NICE_IN_A_FRAME: &str = concat!(
    include_str!("../../../../fixtures/apply/greenhouse-zero-answer.html"),
    "<script>parent.postMessage([typeof RTCPeerConnection, typeof WebTransport, typeof PaymentRequest], '*')</script>"
);
/// A worker of any kind. It asks in the way that a message names, and answers at the port of that message.
const WORKER: &str = "
const asks = {
  post: (at) => fetch(at, { method: 'POST', body: 'Li' }).then(() => 'went', () => 'stayed'),
  socket: (at) => new Promise((told) => {
    const socket = new WebSocket(at.replace('http', 'ws'));
    socket.onopen = () => told('went');
    socket.onerror = () => told('stayed');
  }),
};
const hear = ({ data: [way, at, port] }) => asks[way](at).then((told) => port.postMessage(told));
onmessage = hear;
onconnect = ({ ports: [port] }) => { port.onmessage = hear; };
";

/// A server that plays the recording of a form.
async fn playing(form: &'static str) -> Result<FakeLlm, Failure> {
    let employer = FakeLlm::start().await?;
    employer.otherwise(move |asked| match asked.path.as_str() {
        "/worker.js" => Reply::new(200, &SCRIPT).chunk(WORKER),
        "/in-a-frame" => Reply::new(200, &PAGE).chunk(NICE_IN_A_FRAME),
        _ => Reply::new(200, &PAGE).chunk(form),
    });
    Ok(employer)
}

fn sent(employer: &FakeLlm, to: &str) -> Vec<Received> {
    let requests = employer.requests().into_iter();
    requests.filter(|one| one.path.starts_with(to)).collect()
}

async fn for_a_test_run(rig: &Rig) -> Result<Tab, Failure> {
    Ok(within(MINUTE, rig.host()?.open_for_test_run()).await??)
}

async fn at_the_form(tab: &Tab, employer: &FakeLlm) -> Outcome {
    let url = format!("{}{FORM}", employer.url());
    let load = |page: Page| async move { page.navigate(&url).await };
    within(MINUTE, tab.run(Deadline::PAGE_LOAD, load)).await??;
    Ok(())
}

/// The method and the path of all that Chrome held back, once there are `count` of them.
async fn held_back(tab: &Tab, count: usize) -> Result<Vec<String>, Failure> {
    let all = async {
        loop {
            let held_back = tab.held_back();
            if held_back.len() >= count {
                return Ok(held_back.iter().map(named).collect());
            }
            read(tab, "1").await?;
        }
    };
    within(MINUTE, all).await.map_err(|late| {
        let held_back: Vec<_> = tab.held_back().iter().map(named).collect();
        format!("Chrome held back {held_back:?} and not {count} requests: {late}")
    })?
}

fn named(one: &HeldBack) -> String {
    format!("{} {} {}", one.method, one.path, one.kind)
}

#[tokio::test]
async fn r9_16_a_press_on_submit_sends_nothing_and_leaves_the_form_as_it_is() -> Outcome {
    let rig = Rig::start().await?;
    let employer = playing(WPFORMS).await?;
    let tab = for_a_test_run(&rig).await?;
    at_the_form(&tab, &employer).await?;
    tab.begins("Submit");
    tab.writes(["", "Li"]);
    click(&tab, "[type=submit]").await?;
    held_back(&tab, 1).await?;
    let expected = HeldBack {
        during: "Submit".to_owned(),
        method: "POST".to_owned(),
        host: "127.0.0.1".to_owned(),
        path: WPFORMS_SENDS.to_owned(),
        kind: "Document".to_owned(),
    };
    assert_eq!(tab.held_back(), [expected]);
    assert_eq!(read(&tab, "location.pathname").await?, FORM);
    assert_eq!(sent(&employer, WPFORMS_SENDS).len(), 0);
    Ok(())
}

/// A portal that knows the candidate from their session needs none of the long texts of a form.
#[tokio::test]
async fn r9_16_no_request_with_a_body_and_no_page_goes_out_after_the_first_write() -> Outcome {
    const ASKS: [(&str, &str); 15] = [
        (
            "POST /asks/short XHR",
            "fetch('/asks/short', { method: 'POST', body: JSON.stringify(['Li', 'Ng', '555', 'Yes', 'Paris']) })",
        ),
        (
            "POST /asks/escaped XHR",
            r#"fetch('/asks/escaped', { method: 'POST', body: '{"email":"asha\\u0040x.io"}' })"#,
        ),
        (
            "POST /asks/base64 XHR",
            "fetch('/asks/base64', { method: 'POST', body: btoa('asha@x.io') })",
        ),
        (
            "POST /asks/resume XHR",
            "const all = new FormData(); all.append('file', new File(['%PDF'], 'resume.pdf')); fetch('/asks/resume', { method: 'POST', body: all })",
        ),
        (
            "POST /asks/empty XHR",
            "fetch('/asks/empty', { method: 'POST' })",
        ),
        (
            "PUT /asks/put XHR",
            "fetch('/asks/put', { method: 'PUT', body: 'Li' })",
        ),
        (
            "OPTIONS /asks/options XHR",
            "fetch('/asks/options', { method: 'OPTIONS', body: 'Li' })",
        ),
        (
            "DELETE /asks/delete XHR",
            "fetch('/asks/delete', { method: 'DELETE' })",
        ),
        (
            "POST /asks/xhr XHR",
            "const ask = new XMLHttpRequest(); ask.open('POST', '/asks/xhr'); ask.send('Li')",
        ),
        (
            "POST /asks/keepalive XHR",
            "fetch('/asks/keepalive', { method: 'POST', body: 'Li', keepalive: true })",
        ),
        (
            "POST /asks/beacon Ping",
            "navigator.sendBeacon('/asks/beacon', 'Li')",
        ),
        (
            "POST /asks/ping Ping",
            "const link = document.createElement('a'); link.href = '#'; link.ping = '/asks/ping'; document.body.append(link); link.click()",
        ),
        (
            "GET /asks/frame Document",
            "document.body.append(Object.assign(document.createElement('iframe'), { src: '/asks/frame?city=Paris' }))",
        ),
        (
            "GET /nice/jobs/5089523101 Document",
            "document.querySelector('form').submit()",
        ),
        (
            "GET /asks/page Document",
            "location.assign('/asks/page?city=Paris')",
        ),
    ];
    let rig = Rig::start().await?;
    let employer = playing(NICE).await?;
    let tab = for_a_test_run(&rig).await?;
    at_the_form(&tab, &employer).await?;
    let before = "fetch('/before', { method: 'POST', body: 'Li' }).then((reply) => reply.status)";
    assert_eq!(read(&tab, before).await?, 200);

    tab.writes([EMAIL, "Li\nBengaluru"]);
    for (at, (_, ask)) in ASKS.iter().enumerate() {
        read(&tab, &format!("void (() => {{ {ask}; }})()")).await?;
        held_back(&tab, at + 1).await?;
    }
    assert_eq!(held_back(&tab, 0).await?, ASKS.map(|(asked, _)| asked));
    let after = "fetch('/after?city=Bengaluru').then((reply) => reply.status)";
    assert_eq!(read(&tab, after).await?, 200);
    assert_eq!(sent(&employer, "/asks").len(), 0);
    assert_eq!(sent(&employer, "/nice").len(), 0);
    assert_eq!(read(&tab, "location.pathname").await?, FORM);
    Ok(())
}

#[tokio::test]
async fn r9_16_an_address_that_holds_a_text_of_the_form_stays_however_it_is_written() -> Outcome {
    const ASKS: [(&str, &str); 10] = [
        (
            "/asks/plain",
            "fetch('/asks/plain?' + new URLSearchParams({ pay }))",
        ),
        (
            "/asks/picture",
            "new Image().src = '/asks/picture?pay=' + encodeURIComponent(pay)",
        ),
        ("/asks/INR%202,500,000", "fetch('/asks/' + pay)"),
        ("/asks/line", "fetch('/asks/line?letter=Dear+team,')"),
        (
            "/asks/twice",
            "fetch('/asks/twice?pay=' + encodeURIComponent(encodeURIComponent(pay)))",
        ),
        ("/asks/email", "fetch('/asks/email?to=ASHA%40x.io')"),
        (
            "/asks/escaped",
            r"fetch('/asks/escaped?all=' + encodeURIComponent('{\'email\':\'asha\\u0040x.io\'}'))",
        ),
        (
            "/asks/nested",
            r"fetch('/asks/nested?all=' + encodeURIComponent('{\'all\':\'asha\\\\u0040x.io\'}'))",
        ),
        (
            "/asks/header",
            "fetch('/asks/header', { headers: { answer: pay } })",
        ),
        (
            "/asks/cookie",
            "document.cookie = 'draft=' + encodeURIComponent(pay) + '; path=/asks/cookie'; fetch('/asks/cookie')",
        ),
    ];
    let rig = Rig::start().await?;
    let employer = playing(NICE).await?;
    let tab = for_a_test_run(&rig).await?;
    at_the_form(&tab, &employer).await?;
    tab.writes([EMAIL, &format!("Dear team,\n{PAY}")]);
    for (at, (_, ask)) in ASKS.iter().enumerate() {
        read(&tab, &format!("void ((pay) => {{ {ask}; }})('{PAY}')")).await?;
        held_back(&tab, at + 1).await?;
    }
    let paths: Vec<_> = tab.held_back().into_iter().map(|one| one.path).collect();
    assert_eq!(paths, ASKS.map(|(path, _)| path));
    assert_eq!(sent(&employer, "/asks").len(), 0);
    Ok(())
}

/// The `Fetch` domain of Chrome does not show a WebSocket, a WebRTC connection, a WebTransport connection, the
/// address of a payment method, a background fetch, a FedCM request, or what a body streams after its request
/// went out.
#[tokio::test]
async fn r9_16_what_chrome_does_not_ask_the_app_about_does_not_go_out_either() -> Outcome {
    const FROM_WORKERS: &str = "(way) => (async () => {
        const { installing, active } = await navigator.serviceWorker.register('/worker.js');
        const service = installing ?? active;
        while (service.state !== 'activated') {
            await new Promise((changed) => (service.onstatechange = changed));
        }
        const workers = [new Worker('/worker.js'), new SharedWorker('/worker.js').port, service];
        return Promise.all(workers.map((worker) => new Promise((told) => {
            const { port1, port2 } = new MessageChannel();
            port1.onmessage = ({ data }) => told(data);
            worker.postMessage([way, location.origin + '/asks/' + way, port2], [port2]);
        })));
    })()";
    const FROM_THE_PAGE: &str = "new Promise((told) => {
        const socket = new WebSocket(location.origin.replace('http', 'ws') + '/asks/page');
        socket.onopen = () => told('went');
        socket.onerror = () => told('stayed');
    })";
    const IN_A_FRAME: &str = "new Promise((told) => {
        addEventListener('message', ({ data }) => told(data));
        const at = location.origin.replace('127.0.0.1', 'localhost') + '/in-a-frame';
        document.body.append(Object.assign(document.createElement('iframe'), { src: at }));
    })";
    const BY_THE_BROWSER: &str = "navigator.serviceWorker.getRegistration().then((service) => {
        const streams = { method: 'POST', body: new ReadableStream(), duplex: 'half' };
        const is_a_stream = !new Request('/', streams).headers.has('content-type');
        return ['backgroundFetch' in service, 'IdentityCredential' in globalThis, is_a_stream];
    })";
    let rig = Rig::start().await?;
    let employer = playing(NICE).await?;
    let tab = for_a_test_run(&rig).await?;
    at_the_form(&tab, &employer).await?;
    assert_eq!(
        read(&tab, IN_A_FRAME).await?,
        json!(["undefined", "undefined", "undefined"])
    );
    tab.writes([EMAIL, ""]);
    let stayed = json!(["stayed", "stayed", "stayed"]);
    for way in ["post", "socket"] {
        let told = read(&tab, &format!("({FROM_WORKERS})('{way}')")).await?;
        assert_eq!(told, stayed, "a {way} of a worker went out");
    }
    assert_eq!(read(&tab, FROM_THE_PAGE).await?, "stayed");
    assert_eq!(
        read(&tab, BY_THE_BROWSER).await?,
        json!([false, false, false])
    );
    assert_eq!(sent(&employer, "/asks").len(), 0);
    Ok(())
}

/// A site can have Chrome itself post a report of each picture that the site forbids, with the address of that
/// picture. Chrome does so for a page of HTTPS alone.
#[tokio::test]
async fn r9_16_a_report_that_a_page_makes_chrome_send_stays() -> Outcome {
    const REPORTS: [(&str, &str); 3] = [
        ("content-type", "text/html; charset=utf-8"),
        ("reporting-endpoints", "answers=\"/asks/report\""),
        (
            "content-security-policy",
            "img-src 'self'; report-to answers",
        ),
    ];
    let employer = Server::tls(&["localhost"], |_| reply(200, &REPORTS, NICE.as_bytes()));
    let employer = employer.await.map_err(|error| error.to_string())?;
    let form = format!("https://localhost:{}", employer.address.port());
    let (testing, real) = (
        Rig::trusting_any_server().await?,
        Rig::trusting_any_server().await?,
    );
    let tabs = [
        ("test", for_a_test_run(&testing).await?),
        (
            "real",
            within(MINUTE, real.host()?.open(Jar::Profile)).await??,
        ),
    ];
    for (run, tab) in &tabs {
        let url = format!("{form}/{run}");
        let load = |page: Page| async move { page.navigate(&url).await };
        within(MINUTE, tab.run(Deadline::PAGE_LOAD, load)).await??;
        tab.writes([EMAIL, ""]);
        read(
            tab,
            "void (new Image().src = 'https://example.com/?city=Paris')",
        )
        .await?;
    }
    let mut seen = employer.seen.subscribe();
    let of = |run: &str, seen: &[Request]| {
        let page = format!("{form}/{run}");
        let mut reports = seen.iter().filter(|one| one.path == "/asks/report");
        reports.any(|report| report.body.contains(&page))
    };
    within(MINUTE, seen.wait_for(|seen| of("real", seen))).await??;
    assert!(!of("test", &employer.seen()), "{:#?}", employer.seen());
    Ok(())
}

#[tokio::test]
async fn r9_16_the_last_beacon_of_a_page_that_closes_stays() -> Outcome {
    const LAST: &str =
        "addEventListener('pagehide', () => navigator.sendBeacon('/asks/last', 'Li'))";
    let rig = Rig::start().await?;
    let employer = playing(NICE).await?;
    let (tab, other) = (for_a_test_run(&rig).await?, for_a_test_run(&rig).await?);
    at_the_form(&tab, &employer).await?;
    read(&tab, &format!("void {LAST}")).await?;
    tab.writes([EMAIL, ""]);
    within(MINUTE, tab.close()).await??;
    assert_eq!(held_back(&other, 1).await?, ["POST /asks/last Ping"]);
    assert_eq!(sent(&employer, "/asks").len(), 0);
    Ok(())
}

/// The status that the page gets for a POST, or "stayed".
async fn posts(tab: &Tab) -> Result<Value, Failure> {
    let ask = "fetch('/asks', { method: 'POST', body: 'Li' }).then((reply) => reply.status, () => 'stayed')";
    read(tab, ask).await
}

/// A guard lasts for as long as its Chrome does, and nothing takes it off. So a run gets a Chrome of its kind
/// that no test run wrote in.
#[tokio::test]
async fn r9_16_a_test_run_and_a_real_run_never_share_a_chrome() -> Outcome {
    let rig = Rig::start().await?;
    let host = rig.host()?;
    let employer = playing(NICE).await?;
    let real = within(MINUTE, host.open(Jar::Profile)).await??;
    let of_the_real_run = rig.chromes("chrome")?;
    let ends = async {
        for _ in 0..5 {
            at_the_form(&real, &employer).await?;
        }
        assert_eq!(rig.chromes("chrome")?, of_the_real_run);
        Ok::<_, Failure>(within(MINUTE, real.close()).await??)
    };
    let (first, ended) = tokio::join!(for_a_test_run(&rig), ends);
    ended?;
    let (first, second) = (first?, for_a_test_run(&rig).await?);
    let of_the_first = rig.chromes("chrome")?;
    assert_eq!(of_the_first.len(), 1, "the 2 tabs are in 2 Chromes");
    assert_ne!(of_the_first, of_the_real_run);
    at_the_form(&second, &employer).await?;
    first.writes([EMAIL, ""]);
    assert_eq!(posts(&second).await?, "stayed");
    drop((first, second));

    within(MINUTE, host.start(true)).await??;
    let started = rig.chromes("chrome")?;
    assert_ne!(started, of_the_first);
    let next = for_a_test_run(&rig).await?;
    assert_eq!(rig.chromes("chrome")?, started);
    at_the_form(&next, &employer).await?;
    assert_eq!(next.held_back(), []);
    next.writes([EMAIL, ""]);
    assert_eq!(posts(&next).await?, "stayed");
    drop(next);

    let real = within(MINUTE, host.open(Jar::Profile)).await??;
    real.writes([EMAIL, ""]);
    at_the_form(&real, &employer).await?;
    assert_eq!(posts(&real).await?, 200);
    assert_eq!(real.held_back(), []);
    Ok(())
}
