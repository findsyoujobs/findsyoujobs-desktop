//! The job boards that a scan reads in Chrome: recorded pages in a real Chrome, from the search to the list.

use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{self, AtomicBool, AtomicUsize};

use findsyoujobs_core::browser::{Host, Screen, installed_at};
use findsyoujobs_core::clock::Deadline;
use findsyoujobs_sources::job_boards::{JobBoard, shipped};
use findsyoujobs_store::{MIGRATIONS, jobs, sources};
use tokio::task::spawn_blocking;

use super::*;
use crate::left_out::{berlin, place, pune};
use crate::program::write_program;

/// 2026-12-31 at 00:00 UTC, the day of the recordings.
const RECORDED: i64 = 1_798_675_200_000;
/// Longer than the app takes from a click to the end of a scan of 2 jobs.
const A_WHILE: Deadline = Deadline::lasting(Duration::from_secs(5));
/// How long the app waits for the end of the load of a page of results.
const LOAD_END: Duration = Duration::from_secs(10);
/// Each board's own site, and its name on this machine.
const SITES: [(&str, &str); 12] = [
    ("https://www.arbeitsagentur.de", "http://agency.localhost"),
    ("https://www.xing.com", "http://xing.localhost"),
    ("https://www.reed.co.uk", "http://reed.localhost"),
    ("https://www.foundit.in", "http://foundit.localhost"),
    ("https://www.glassdoor.co.in", "http://glassdoor.localhost"),
    (
        "https://www.glassdoor.com",
        "http://www.glassdoor.localhost",
    ),
    ("https://in.indeed.com", "http://indeed.localhost"),
    ("https://de.indeed.com", "http://de.indeed.localhost"),
    ("https://jp.indeed.com", "http://jp.indeed.localhost"),
    ("https://www.indeed.com", "http://www.indeed.localhost"),
    ("https://www.instahyre.com", "http://instahyre.localhost"),
    ("https://www.naukri.com", "http://naukri.localhost"),
];
const AGENCY: &[(&str, &str)] = &[
    ("/jobsuche/suche", "arbeitsagentur.html"),
    (
        "/jobsuche/jobdetail/10001-1004204209-S",
        "arbeitsagentur-detail.html",
    ),
    (
        "/jobsuche/jobdetail/12336-a26f1128j0459515-S",
        "arbeitsagentur-elsewhere.html",
    ),
];
const XING: &[(&str, &str)] = &[
    (
        "/jobs/berlin-software-engineer-plattformen-anwendungen-158813256",
        "xing-detail.html",
    ),
    (
        "/jobs/berlin-senior-software-engineer-ki-gestuetzte-entwicklung-159611552",
        "xing-senior-detail.html",
    ),
];
const REED: &[(&str, &str)] = &[
    (
        "/jobs/ai-software-engineer-investment-management-c-net-angular/57716391",
        "reed-detail.html",
    ),
    ("/jobs", "reed.html"),
];

const INDEED: &[(&str, &str)] = &[
    ("/jobs", "indeed.html"),
    ("/rc/clk?jk=ece9a6a24cf32bc1", "indeed.html"),
    ("/rc/clk?jk=199898564eddf28a", "indeed-second.html"),
];

fn bavaria() -> Value {
    place(2_951_839, "Bavaria", "region")
}

fn bengaluru() -> Value {
    place(1_277_333, "Bengaluru", "city")
}

fn london() -> Value {
    place(2_643_743, "London", "city")
}

/// Answers with the first recorded page whose path the asked one starts with. Its links lead to the test's own site.
fn recorded(request: &server::Request, pages: &[(&str, &str)]) -> Answer {
    let page = pages
        .iter()
        .find(|(path, _)| request.path.starts_with(path));
    let Some(Ok(page)) = page.map(|(_, page)| fixture(&format!("boards/{page}"))) else {
        return reply(404, &[], b"not here");
    };
    let port = request.host.rsplit(':').next().unwrap_or_default();
    let page = on_this_machine(&page, port);
    let kind = [("content-type", "text/html; charset=utf-8")];
    reply(200, &kind, page.as_bytes())
}

/// XING, whose search for a software engineer in Berlin has 1 page of results.
fn xing(request: &server::Request) -> Answer {
    let list = match request.path.ends_with("&page=1") {
        true => "xing.html",
        false => "xing-none.html",
    };
    recorded(request, &[&[("/jobs/search", list)], XING].concat())
}

fn on_this_machine(text: &str, port: &str) -> String {
    let on_port =
        |text: String, (site, here): &(&str, &str)| text.replace(site, &format!("{here}:{port}"));
    SITES.iter().fold(text.to_owned(), on_port)
}

/// The rows of these boards, on the test's own site. A name that comes again is a board of its own. A board with
/// several sites is the one of India, and `indeed DE` the one of Germany.
fn rows(names: &[&str], port: u16) -> Result<&'static [JobBoard], Box<dyn Error>> {
    let shipped = shipped()?.rows;
    let mut rows: Vec<JobBoard> = Vec::new();
    for name in names {
        let (name, country) = name.split_once(' ').unwrap_or((name, "IN"));
        let sites = shipped.iter().filter(|row| row.name == name);
        let row = sites.clone().find(|row| row.serves(country));
        let mut row = row.or(sites.clone().next()).ok_or("no such board")?.clone();
        while rows.iter().any(|other| other.url == row.url) {
            row.url.push('+');
        }
        rows.push(row);
    }
    let text = on_this_machine(&serde_json::to_string(&rows)?, &port.to_string());
    let rows: Vec<JobBoard> = serde_json::from_str(&text)?;
    Ok(rows.leak())
}

impl App {
    /// The app with no other board than these, which it reads in a real Chrome.
    async fn in_chrome(
        names: &[&str],
        respond: impl Fn(&server::Request) -> Answer + Send + Sync + 'static,
    ) -> Result<Self, Box<dyn Error>> {
        Self::on_boards(TempDir::new()?, |port| rows(names, port), respond).await
    }

    async fn on_boards(
        folder: TempDir,
        rows: impl FnOnce(u16) -> Result<&'static [JobBoard], Box<dyn Error>>,
        respond: impl Fn(&server::Request) -> Answer + Send + Sync + 'static,
    ) -> Result<Self, Box<dyn Error>> {
        Self::in_the_first_of(installed_at(), folder, rows, respond).await
    }

    async fn in_the_first_of(
        chromes: Vec<PathBuf>,
        folder: TempDir,
        rows: impl FnOnce(u16) -> Result<&'static [JobBoard], Box<dyn Error>>,
        respond: impl Fn(&server::Request) -> Answer + Send + Sync + 'static,
    ) -> Result<Self, Box<dyn Error>> {
        let server = Server::plain(respond).await?;
        let (mut ctx, seam) = core(folder.path(), server.network(), RECORDED)?;
        keep_boards(&ctx, &[]).await?;
        ctx.job_boards = rows(server.address.port())?;
        ctx.browser = Arc::new(Host::new(chromes, folder.path(), Arc::clone(&ctx.clock)));
        ctx.browser.is_on(Screen {
            width: 3456,
            height: 2234,
            scale: 2.0,
        });
        Self::start(folder, Boards::default(), server, (ctx, seam)).await
    }

    async fn look_for(&self, title: &str, places: Value) -> Outcome {
        self.call("prefs.save", json!({ "titles": [title] }))
            .await?;
        self.call("prefs.save", places).await?;
        Ok(())
    }

    /// The jobs of a tab with their texts, by title.
    async fn whole(&self, tab: &str) -> Result<Vec<Value>, Box<dyn Error>> {
        let mut whole = Vec::new();
        for job in self.jobs(json!({ "tab": tab })).await? {
            whole.push(self.call("jobs.get", json!({ "id": job["id"] })).await?);
        }
        whole.sort_by_key(|job| job["title"].to_string());
        Ok(whole)
    }

    /// The report of a scan in which the page at this path never shows what the app waits for, this many times. The
    /// app's clock moves only once the app had the time to take what the page shows instead.
    async fn report_past(&self, path: &str, hangs: usize) -> Result<Value, Box<dyn Error>> {
        let mut seen = self.server.seen.subscribe();
        let mut report = pin!(self.report());
        for hang in 1..=hangs {
            let is_at = |request: &&server::Request| request.path.starts_with(path);
            tokio::select! {
                report = &mut report => return report,
                asked = seen.wait_for(|seen| seen.iter().filter(is_at).count() == hang) => drop(asked?),
            }
            if let Ok(report) = Clock::start(0).within(A_WHILE, &mut report).await {
                return report;
            }
            self.seam.run(Duration::from_secs(45));
        }
        report.await
    }

    /// The pages that Chrome asked for, without the icon that it asks each site for.
    fn pages_asked(&self) -> Vec<String> {
        let mut paths = self.server.paths();
        paths.retain(|path| path != "/favicon.ico");
        paths
    }

    /// Each page of results that Chrome asked for, and whether it said there that it runs headless.
    fn searches(&self) -> Vec<(String, bool)> {
        let mut seen = self.server.seen();
        seen.retain(|request| request.path.contains('?'));
        seen.iter()
            .map(|request| (request.host.clone(), is_headless(request)))
            .collect()
    }

    async fn close(&self) -> Outcome {
        self.ctx.browser.close().await;
        Ok(())
    }
}

/// The same page with other words in it, as long as the ones they replace.
fn with_words(page: Answer, words: &str, others: &str) -> Answer {
    assert_eq!(words.len(), others.len());
    match page {
        Answer::Whole(page) => {
            Answer::Whole(String::from_utf8_lossy(&page).replace(words, others).into())
        }
        held => held,
    }
}

fn is_headless(request: &server::Request) -> bool {
    let agent = request.headers.get("user-agent");
    agent.is_some_and(|agent| agent.contains("HeadlessChrome"))
}

fn says(job: &Value, words: &str) -> bool {
    job["description"]
        .as_str()
        .is_some_and(|text| text.contains(words))
}

#[tokio::test]
async fn a_scan_reads_each_result_on_the_job_board_of_the_german_state() -> Outcome {
    let app = App::in_chrome(&["arbeitsagentur"], |request| recorded(request, AGENCY)).await?;
    app.look_for("Engineer", bavaria()).await?;
    app.scan().await?;
    let jobs = app.whole("all").await?;
    let [here, elsewhere] = &jobs[..] else {
        return Err(format!("{jobs:#?}").into());
    };
    assert_eq!(
        here["title"],
        "Junior Systems Engineer (m/w/d) Anforderungen und Sicherheit"
    );
    assert_eq!(here["company"], "Sitegeist GmbH");
    assert_eq!(here["location"], "München, Germany");
    assert_eq!(here["source"], "arbeitsagentur");
    assert_eq!(here["posted_at"], RECORDED - 7 * DAY);
    assert!(says(here, "Hochdruckwasser"), "{here}");
    assert_eq!(elsewhere["company"], "TÜV SÜD AG");
    assert_eq!(elsewhere["description"], "");
    let mut errors: Vec<_> = app.jobs(json!({})).await?;
    errors.retain(|job| job["id"] == elsewhere["id"]);
    assert_eq!(errors[0]["text_error"], "posting_empty");
    assert_eq!(app.unread().await?, []);
    let asked = app.pages_asked();
    let search = "/jobsuche/suche?angebotsart=1&was=Engineer&wo=Bayern+%28Bundesland%29&umkreis=25&sort=veroeffdatum&page=";
    assert_eq!(asked[0], format!("{search}1"));
    for page in 1..=4 {
        assert!(asked.contains(&format!("{search}{page}")), "{asked:?}");
    }
    assert!(!asked.contains(&format!("{search}5")), "{asked:?}");
    app.close().await
}

#[tokio::test]
async fn a_scan_reads_a_job_that_opens_in_a_tab_of_its_own() -> Outcome {
    let app = App::in_chrome(&["xing"], xing).await?;
    app.look_for("Software Engineer", berlin()).await?;
    let report = app.report().await?;
    assert_eq!(report["fetched"], 3);
    let advert = "Softwareentwickler / Technischer Berater Prozessdigitalisierung (m/w/d) Vollzeit oder Teilzeit";
    assert_eq!(report["dropped"][0]["job"], advert);
    assert_eq!(report["dropped"].as_array().map(Vec::len), Some(1));
    let jobs = app.whole("all").await?;
    let [senior, engineer] = &jobs[..] else {
        return Err(format!("{jobs:#?}").into());
    };
    assert_eq!(senior["company"], "BearingPoint GmbH");
    assert!(says(senior, "Ministerien und Behörden"), "{senior}");
    assert_eq!(senior["location"], "Berlin");
    assert_eq!(senior["posted_at"], 1_798_665_463_000_i64);
    assert_eq!(engineer["company"], "Korsch AG");
    assert!(says(engineer, "Hightech-Tablettiermaschinen"), "{engineer}");
    assert_eq!(engineer["pay"]["text"], "€56,500 – €70,500");
    assert_eq!(app.unread().await?, []);
    let asked = app.pages_asked();
    let searches = asked.iter().filter(|path| path.starts_with("/jobs/search"));
    assert_eq!(searches.count(), 2, "page 2 has no job: {asked:?}");
    app.close().await
}

/// The 5 results of 2 recorded pages, in a search that says it found 5.
#[tokio::test]
async fn a_scan_goes_on_at_the_page_of_results_that_failed_and_ends_at_the_last_one() -> Outcome {
    let failed = AtomicBool::new(false);
    let app = App::in_chrome(&["reed"], move |request| {
        if request.path.starts_with("/jobs/") {
            return recorded(request, &[("/jobs/", "reed-detail.html")]);
        }
        if request.path.ends_with("&pageno=1") {
            return with_words(recorded(request, REED), ">211 ", ">005 ");
        }
        let is_second = request.path.ends_with("&pageno=2");
        if is_second && !failed.swap(true, atomic::Ordering::Relaxed) {
            return reply(503, &[], b"later");
        }
        let second = recorded(request, &[("/jobs", "reed-2.html")]);
        with_words(second, ">1,116 ", ">0,005 ")
    })
    .await?;
    app.look_for("Software Developer", london()).await?;
    let report = app.report().await?;
    assert_eq!(report["failure"], Value::Null, "{report}");
    assert_eq!(report["fetched"], 5, "3 jobs on page 1 and 2 on page 2");
    assert_eq!(report["inserted"], 3, "{report}");
    let asked = app.pages_asked();
    let pages: BTreeSet<_> = asked
        .iter()
        .filter_map(|path| path.split_once("&pageno="))
        .map(|(_, page)| page)
        .collect();
    assert_eq!(Vec::from_iter(pages), ["1", "2"], "{asked:?}");
    let is_headless = |(_, is_headless): &(String, bool)| *is_headless;
    assert!(app.searches().iter().all(is_headless), "503 is no refusal");
    let again = app.report().await?;
    assert_eq!(
        (&again["seen_again"], &again["inserted"]),
        (&json!(3), &json!(0))
    );
    app.close().await
}

/// The page of a job that answers 404 has no text to wait for.
#[tokio::test]
async fn a_job_whose_text_does_not_come_is_read_on_a_second_try() -> Outcome {
    let asked = AtomicUsize::new(0);
    let app = App::in_chrome(&["reed"], move |request| {
        let is_job = request.path.starts_with(REED[0].0);
        if is_job && asked.fetch_add(1, atomic::Ordering::Relaxed) == 0 {
            return reply(404, &[], b"not here");
        }
        recorded(request, REED)
    })
    .await?;
    app.look_for("AI Software Engineer", london()).await?;
    let report = app.report_past(REED[0].0, 1).await?;
    assert_eq!(report["failure"], Value::Null, "{report}");
    let job = app.first_in("all").await?;
    assert!(says(&job, "RESTful APIs and microservices"), "{job}");
    let link = format!(
        "http://reed.localhost:{}{}",
        app.server.address.port(),
        REED[0].0
    );
    assert_eq!(job["url"], link, "without the words of the search");
    app.close().await
}

/// Reed with 2 recorded pages of results. The first has 1 job for a software developer, and the second has 2.
fn reed_on_2_pages(request: &server::Request) -> Answer {
    let list = match request.path.ends_with("&pageno=2") {
        true => "reed-2.html",
        false => "reed.html",
    };
    recorded(request, &[("/jobs/", "reed-detail.html"), ("/jobs", list)])
}

const FIRST_OF_REED: &str = "/jobs/trainee-software-developer/57610261";

/// The pages of jobs that Chrome asked for, and the pages of results.
fn jobs_and_results(app: &App) -> (Vec<String>, BTreeSet<String>) {
    let (jobs, results): (Vec<_>, Vec<_>) = app
        .pages_asked()
        .into_iter()
        .partition(|path| path.starts_with("/jobs/"));
    let job = |path: String| path.split('?').next().map(str::to_owned);
    let number = |path: &String| Some(path.split_once("&pageno=")?.1.to_owned());
    (
        jobs.into_iter().filter_map(job).collect(),
        results.iter().filter_map(number).collect(),
    )
}

#[tokio::test]
async fn a_job_whose_text_does_not_come_takes_no_page_of_results_from_the_candidate() -> Outcome {
    let app = App::in_chrome(&["reed"], |request| {
        match request.path.starts_with(FIRST_OF_REED) {
            true => reply(404, &[], b"not here"),
            false => reed_on_2_pages(request),
        }
    })
    .await?;
    app.look_for("Software Developer", london()).await?;
    let report = app.report_past(FIRST_OF_REED, 2).await?;
    assert_eq!(report["failure"], Value::Null, "{report}");
    assert_eq!(
        (&report["inserted"], &report["waiting"]),
        (&json!(2), &json!(1)),
        "{report}"
    );
    let (jobs, results) = jobs_and_results(&app);
    assert_eq!(jobs[..2], [FIRST_OF_REED, FIRST_OF_REED]);
    assert_eq!(jobs.len(), 4, "{jobs:?}");
    assert!(results.contains("2"), "{results:?}");
    app.close().await
}

#[tokio::test]
async fn a_scan_leaves_a_job_board_whose_texts_do_not_come() -> Outcome {
    let app = App::in_chrome(&["reed"], |request| {
        match request.path.starts_with("/jobs/") {
            true => reply(404, &[], b"not here"),
            false => reed_on_2_pages(request),
        }
    })
    .await?;
    app.look_for("Software Developer", london()).await?;
    let report = app.report_past("/jobs/", 3).await?;
    assert_eq!(report["failure"]["code"], "board_timed_out", "{report}");
    assert_eq!(report["waiting"], 3, "{report}");
    let (jobs, results) = jobs_and_results(&app);
    assert_eq!(jobs[..2], [FIRST_OF_REED, FIRST_OF_REED]);
    assert_eq!(jobs.len(), 3, "{jobs:?}");
    assert_eq!(Vec::from_iter(results), ["1", "2"]);
    app.close().await
}

#[tokio::test]
async fn a_page_whose_results_the_app_cant_read_says_so() -> Outcome {
    let app = App::in_chrome(&["xing"], |request| {
        let list = recorded(request, &[("/jobs/search", "xing.html")]);
        with_words(list, "href=\"/jobs/", "data=\"/jobs/")
    })
    .await?;
    app.look_for("Software Engineer", berlin()).await?;
    app.scan().await?;
    let xing = format!("http://xing.localhost:{}/jobs", app.server.address.port());
    assert_eq!(app.unread().await?, [(xing, "board_unreadable".to_owned())]);
    app.close().await
}

#[tokio::test]
async fn a_job_board_that_refuses_the_app_leaves_the_others_read() -> Outcome {
    let app = App::in_chrome(&["xing", "reed"], |request| {
        if request.path.starts_with("/jobs/search") {
            return reply(403, &[], b"no");
        }
        recorded(request, REED)
    })
    .await?;
    let places = json!({ "places": [berlin()["places"][0], london()["places"][0]] });
    app.look_for("Software Engineer", places).await?;
    app.scan().await?;
    let jobs = app.whole("all").await?;
    let [job] = &jobs[..] else {
        return Err(format!("{jobs:#?}").into());
    };
    assert_eq!(job["company"], "Akkodis");
    assert_eq!(job["location"], "London, United Kingdom");
    assert_eq!(job["workplace"], "hybrid");
    assert!(says(job, "RESTful APIs and microservices"), "{job}");
    let xing = format!("http://xing.localhost:{}/jobs", app.server.address.port());
    assert_eq!(app.unread().await?, [(xing, "board_refused".to_owned())]);
    let boards = app.job_boards().await?;
    assert_eq!(boards[0]["source"], "xing");
    assert_eq!(boards[0]["last_read"]["failure"], "board_refused");
    app.close().await
}

/// Reed refuses a headless Chrome while Xing still reads its jobs in it.
#[tokio::test]
async fn a_board_that_refuses_a_headless_chrome_is_read_in_the_users_own() -> Outcome {
    let app = App::in_chrome(&["xing", "reed"], |request| {
        if request.host.starts_with("xing") {
            return xing(request);
        }
        if is_headless(request) {
            return reply(403, &[], b"no");
        }
        recorded(request, REED)
    })
    .await?;
    let places = json!({ "places": [berlin()["places"][0], london()["places"][0]] });
    app.look_for("Software Engineer", places).await?;
    app.scan().await?;
    assert_eq!(app.unread().await?, []);
    let jobs = app.whole("all").await?;
    let companies: Vec<_> = jobs.iter().map(|job| &job["company"]).collect();
    assert_eq!(companies, ["BearingPoint GmbH", "Akkodis", "Korsch AG"]);
    assert!(says(&jobs[1], "RESTful APIs and microservices"));
    let of_reed = |searches: Vec<(String, bool)>| -> Vec<bool> {
        let of_reed = searches
            .into_iter()
            .filter(|(host, _)| host.starts_with("reed"));
        of_reed.map(|(_, is_headless)| is_headless).collect()
    };
    let first = of_reed(app.searches());
    assert_eq!(first.iter().filter(|headless| **headless).count(), 1);
    assert!(first[0] && first.len() > 1, "{first:?}");
    app.scan().await?;
    let second = &of_reed(app.searches())[first.len()..];
    assert!(!second.is_empty() && !second.contains(&true), "{second:?}");
    app.close().await
}

#[tokio::test]
async fn a_board_that_refuses_the_users_own_chrome_too_is_not_read() -> Outcome {
    let app = App::in_chrome(&["reed"], |_| reply(403, &[], b"no")).await?;
    app.look_for("Software Engineer", london()).await?;
    app.scan().await?;
    let reed = format!("http://reed.localhost:{}/jobs", app.server.address.port());
    assert_eq!(app.unread().await?, [(reed, "board_refused".to_owned())]);
    let asked: Vec<bool> = app.searches().into_iter().map(|(_, own)| own).collect();
    assert_eq!(
        asked,
        [true, false, false],
        "2 tries, and 1 more in headless"
    );
    app.close().await
}

/// The browser host starts Chrome again after 15 s, so the board needs no second try.
#[tokio::test]
async fn a_board_is_read_in_its_first_try_when_chrome_hangs_at_its_start() -> Outcome {
    let folder = TempDir::new()?;
    let chrome = installed_at().into_iter().find(|chrome| chrome.is_file());
    let chrome = chrome.ok_or("this computer has no Google Chrome")?;
    let [hangs_once, hung, started] =
        ["hangs-once", "hung", "started"].map(|name| folder.path().join(name));
    let made = Command::new("mkfifo").arg(&started).status()?;
    assert!(made.success(), "mkfifo: {made}");
    let script = format!(
        "#!/bin/sh\nmkdir '{}' 2>/dev/null && echo up >'{}' && exec tail -f /dev/null\nexec '{}' \"$@\"\n",
        hung.display(),
        started.display(),
        chrome.display()
    );
    write_program(&hangs_once, &script)?;
    let xings = |port| rows(&["xing"], port);
    let app = App::in_the_first_of(vec![hangs_once], folder, xings, xing).await?;
    app.look_for("Software Engineer", berlin()).await?;
    let the_first_hangs = async {
        let says = spawn_blocking(|| {
            let mut line = String::new();
            let mut pipe = BufReader::new(fs::File::open(started)?);
            pipe.read_line(&mut line).map(|_| line)
        });
        assert_eq!(says.await??, "up\n");
        assert_eq!(app.pages_asked(), Vec::<String>::new());
        app.seam.run(STANDS_STILL);
        Ok::<_, Box<dyn Error>>(())
    };
    let (report, passed) = tokio::join!(app.report(), the_first_hangs);
    passed?;
    assert_eq!(report?["failure"], Value::Null);
    assert_eq!(app.whole("all").await?.len(), 2);
    app.close().await
}

#[tokio::test]
async fn a_board_whose_chrome_does_not_start_gets_1_try() -> Outcome {
    let folder = TempDir::new()?;
    let [breaks, starts] = ["breaks", "starts"].map(|name| folder.path().join(name));
    let script = format!("#!/bin/sh\necho 1 >>'{}'\nexit 3\n", starts.display());
    write_program(&breaks, &script)?;
    let xings = |port| rows(&["xing"], port);
    let app = App::in_the_first_of(vec![breaks], folder, xings, xing).await?;
    app.look_for("Software Engineer", berlin()).await?;
    let report = app.report().await?;
    assert_eq!(report["failure"]["code"], "browser_failed");
    assert_eq!(fs::read_to_string(starts)?, "1\n");
    app.close().await
}

/// The scan reads 8 boards at once. The first one fails and waits for its second turn until 1 of the other 8 is done,
/// and those wait for a Chrome with no open tab.
#[tokio::test]
async fn a_board_that_waits_for_its_second_turn_holds_up_no_other_one() -> Outcome {
    let names = [&["xing"][..], &["reed"; 8]].concat();
    let app = App::in_chrome(&names, |request| match is_headless(request) {
        _ if request.host.starts_with("xing") => reply(503, &[], b"later"),
        true => reply(403, &[], b"no"),
        false => recorded(request, &[("/jobs", "reed-none.html")]),
    })
    .await?;
    let places = json!({ "places": [berlin()["places"][0], london()["places"][0]] });
    app.look_for("Software Engineer", places).await?;
    app.scan().await?;
    let unread = app.unread().await?;
    let [(xing, _)] = &unread[..] else {
        return Err(format!("{unread:?}").into());
    };
    assert!(xing.starts_with("http://xing"), "{xing}");
    app.close().await
}

#[tokio::test]
async fn the_wanted_places_decide_which_job_boards_a_scan_reads() -> Outcome {
    let all = ["arbeitsagentur", "xing", "reed"];
    let none = |request: &server::Request| {
        let pages = [
            ("/jobs/search", "xing-none.html"),
            ("/jobs", "reed-none.html"),
        ];
        recorded(request, &pages)
    };
    let app = App::in_chrome(&all, none).await?;
    app.look_for("Pilot", pune()).await?;
    assert_eq!(app.report().await?, Value::Null);
    assert_eq!(
        app.pages_asked(),
        Vec::<String>::new(),
        "no row serves India"
    );
    app.call("settings.update", json!({ "country": "AT" }))
        .await?;
    app.scan().await?;
    assert_eq!(
        app.pages_asked(),
        Vec::<String>::new(),
        "the places come first"
    );
    app.call("prefs.save", json!({ "places": [] })).await?;
    app.scan().await?;
    let search = "/jobs/search?keywords=Pilot&location=&sort=date&page=1";
    assert_eq!(app.pages_asked(), [search], "the user lives in Austria");
    assert_eq!(app.jobs(json!({})).await?, Vec::<Value>::new());
    assert_eq!(app.unread().await?, []);
    let scotland = &place(2_638_360, "Scotland", "region")["places"][0];
    let wales = &place(2_634_895, "Wales", "region")["places"][0];
    app.call("prefs.save", json!({ "places": [scotland, wales] }))
        .await?;
    app.scan().await?;
    let reed = "/jobs?keywords=Pilot&location=&dateCreatedOffSet=lastweek&pageno=1";
    assert_eq!(app.pages_asked(), [search, reed], "Reed finds neither");
    app.close().await
}

/// Texas and Virginia both have an Arlington, and Washington is a city and a state. The other boards answer 404, so the
/// app asks for their pages 2 times.
#[tokio::test]
async fn only_an_american_site_gets_the_state_of_a_wanted_city() -> Outcome {
    let none = |request: &server::Request| match request.host.starts_with("www") {
        true => recorded(
            request,
            &[
                ("/jobs", "indeed-none.html"),
                ("/Job/", "glassdoor-none.html"),
            ],
        ),
        false => reply(404, &[], b""),
    };
    let boards = ["arbeitsagentur", "xing", "reed", "naukri", "glassdoor"];
    let sites = ["glassdoor US", "indeed DE", "indeed IN", "indeed US"];
    let app = App::in_chrome(&[&boards[..], &sites].concat(), none).await?;
    let american = [
        place(4_671_240, "Arlington, Texas, United States", "city"),
        place(4_744_709, "Arlington, Virginia, United States", "city"),
        place(
            4_140_963,
            "Washington, District of Columbia, United States",
            "city",
        ),
        place(5_815_135, "Washington, United States", "region"),
        place(5_128_581, "New York City, New York, United States", "city"),
        place(5_128_638, "New York, United States", "region"),
    ];
    let others = [berlin(), london(), bengaluru()];
    let places = american.iter().chain(&others);
    let places: Vec<_> = places.map(|wanted| &wanted["places"][0]).collect();
    app.look_for("Pilot", json!({ "places": places })).await?;
    app.scan().await?;
    let mut asked = app.pages_asked();
    asked.sort();
    asked.dedup();
    assert_eq!(
        asked,
        [
            "/Job/Pilot-jobs-SRCH_IC1130337_KO0,5_IP1.htm?fromAge=7",
            "/Job/Pilot-jobs-SRCH_IC1132348_KO0,5_IP1.htm?fromAge=7",
            "/Job/Pilot-jobs-SRCH_IC1138213_KO0,5_IP1.htm?fromAge=7",
            "/Job/Pilot-jobs-SRCH_IC1139951_KO0,5_IP1.htm?fromAge=7",
            "/Job/Pilot-jobs-SRCH_IC2940587_KO0,5_IP1.htm?fromAge=7",
            "/Job/Pilot-jobs-SRCH_IS3020_KO0,5_IP1.htm?fromAge=7",
            "/Job/Pilot-jobs-SRCH_IS428_KO0,5_IP1.htm?fromAge=7",
            "/jobs/search?keywords=Pilot&location=Berlin&sort=date&page=1",
            "/jobs?k=Pilot&l=Bengaluru&pageNo=1",
            "/jobs?keywords=Pilot&location=London&dateCreatedOffSet=lastweek&pageno=1",
            "/jobs?q=Pilot&l=Arlington%2C+Texas&fromage=7",
            "/jobs?q=Pilot&l=Arlington%2C+Virginia&fromage=7",
            "/jobs?q=Pilot&l=Bengaluru&fromage=7",
            "/jobs?q=Pilot&l=Berlin&fromage=7",
            "/jobs?q=Pilot&l=New+York%2C+New+York&fromage=7",
            "/jobs?q=Pilot&l=New+York&fromage=7",
            "/jobs?q=Pilot&l=Washington%2C+District+of+Columbia&fromage=7",
            "/jobs?q=Pilot&l=Washington&fromage=7",
            "/jobsuche/suche?angebotsart=1&was=Pilot&wo=Berlin&umkreis=25&sort=veroeffdatum&page=1",
        ]
    );
    app.close().await
}

/// The label of each of these places means another one too: a part of Visakhapatnam, a part of Hyderabad, a state of the
/// United States, and the city of New York.
#[tokio::test]
async fn r5_37_a_scan_searches_the_wanted_place_and_not_another_one_that_its_name_means() -> Outcome
{
    let none = |request: &server::Request| recorded(request, &[("/jobs", "indeed-none.html")]);
    let app = App::in_chrome(&["indeed IN", "indeed US"], none).await?;
    let wanted = [
        place(1_253_102, "Visakhapatnam, Andhra Pradesh, India", "city"),
        place(1_256_922, "Secunderabad, Telangana, India", "city"),
        place(614_540, "Georgia", "country"),
        place(5_128_638, "New York, United States", "region"),
    ];
    let places: Vec<_> = wanted.iter().map(|wanted| &wanted["places"][0]).collect();
    app.look_for("Pilot", json!({ "places": places })).await?;
    app.scan().await?;
    let mut asked = app.pages_asked();
    asked.sort();
    let searches = ["New+York", "Secunderabad", "Visakhapatnam"];
    assert_eq!(
        asked,
        searches.map(|place| format!("/jobs?q=Pilot&l={place}&fromage=7"))
    );
    app.close().await
}

/// The index has no Koregaon Park.
#[tokio::test]
async fn a_scan_searches_the_city_that_the_words_of_a_typed_place_name() -> Outcome {
    let none = |request: &server::Request| recorded(request, &[("/jobs", "indeed-none.html")]);
    let app = App::in_chrome(&["indeed IN"], none).await?;
    let typed = json!({ "geonames_id": null, "label": "Koregaon Park, Pune", "kind": "typed" });
    app.look_for("Pilot", json!({ "places": [typed] })).await?;
    app.scan().await?;
    assert_eq!(app.pages_asked(), ["/jobs?q=Pilot&l=Pune&fromage=7"]);
    app.close().await
}

/// XING serves Berlin, Reed serves London, and Naukri serves neither.
#[tokio::test]
async fn r5_40_a_scan_leaves_out_a_job_board_from_the_moment_the_user_turns_it_off() -> Outcome {
    let none = |request: &server::Request| {
        let pages = [
            ("/jobs/search", "xing-none.html"),
            ("/jobs", "reed-none.html"),
        ];
        recorded(request, &pages)
    };
    let app = App::in_chrome(&["naukri", "reed", "xing"], none).await?;
    let places = json!({ "places": [berlin()["places"][0], london()["places"][0]] });
    app.look_for("Pilot", places).await?;
    let unread = |source, countries, is_enabled| json!({ "source": source, "countries": countries, "is_enabled": is_enabled, "in_list": 0, "last_read": null });
    let reed = json!(["GB"]);
    let xing = json!(["AT", "CH", "DE"]);
    assert_eq!(
        app.job_boards().await?,
        [unread("reed", &reed, true), unread("xing", &xing, true)]
    );
    app.turn("xing", false).await?;
    app.turn("xing", false).await?;
    app.scan().await?;
    let hosts = |app: &App| -> Vec<bool> {
        let searches = app.searches().into_iter();
        searches.map(|(host, _)| host.starts_with("xing")).collect()
    };
    assert_eq!(hosts(&app), [false], "only Reed");
    let read = json!({ "at": RECORDED, "jobs": 0, "not_wanted": 0, "failure": null });
    let boards = app.job_boards().await?;
    assert_eq!(boards[0]["last_read"], read);
    assert_eq!(boards[1], unread("xing", &xing, false));
    app.turn("xing", true).await?;
    app.turn("xing", true).await?;
    app.scan().await?;
    let boards = app.job_boards().await?;
    assert_eq!(boards[1]["is_enabled"], true);
    assert_eq!(boards[1]["last_read"], read);
    assert_eq!(hosts(&app).iter().filter(|xing| **xing).count(), 1);
    app.close().await
}

#[tokio::test]
async fn r5_40_a_job_board_stays_off_while_the_user_looks_in_another_country() -> Outcome {
    let app = App::in_chrome(&["reed", "xing"], |_| reply(404, &[], b"")).await?;
    let on = async || {
        let boards = app.job_boards().await?;
        let on = boards
            .iter()
            .map(|board| json!([board["source"], board["is_enabled"]]));
        Ok::<_, Box<dyn Error>>(json!(on.collect::<Vec<_>>()))
    };
    app.look_for("Pilot", berlin()).await?;
    app.turn("xing", false).await?;
    app.look_for("Pilot", london()).await?;
    assert_eq!(on().await?, json!([["reed", true]]));
    app.look_for("Pilot", berlin()).await?;
    assert_eq!(on().await?, json!([["xing", false]]));
    app.close().await
}

#[tokio::test]
async fn r5_40_a_board_with_a_site_for_each_country_is_1_board_with_1_switch() -> Outcome {
    let scans = Arc::new(AtomicUsize::new(0));
    let ended = scans.clone();
    let app = App::in_chrome(&["indeed DE", "indeed US"], move |request| {
        let refuses = ["de", "www"].get(ended.load(atomic::Ordering::SeqCst));
        match request.host.split('.').next() {
            site if site == refuses.copied() => reply(403, &[], b"no"),
            Some("de") => recorded(request, &[("/jobs", "indeed-de-none.html")]),
            _ => recorded(request, &[("/", "indeed-us.html")]),
        }
    })
    .await?;
    let chicago = place(4_887_398, "Chicago", "city");
    let places = json!({ "places": [berlin()["places"][0], chicago["places"][0]] });
    app.look_for("Pilot", places.clone()).await?;
    let indeed = |is_enabled, in_list, last_read| {
        [
            json!({ "source": "indeed", "countries": ["DE", "US"], "is_enabled": is_enabled, "in_list": in_list, "last_read": last_read }),
        ]
    };
    assert_eq!(app.job_boards().await?, indeed(true, 0, Value::Null));
    let read = |jobs, not_wanted, failure| json!({ "at": RECORDED, "jobs": jobs, "not_wanted": not_wanted, "failure": failure });
    for (jobs, site) in [(1, "de"), (0, "www")] {
        app.scan().await?;
        scans.fetch_add(1, atomic::Ordering::SeqCst);
        let half = indeed(true, 0, read(jobs, jobs, json!("board_refused")));
        assert_eq!(app.job_boards().await?, half, "{site} refuses");
    }
    app.look_for("Software Engineer", places).await?;
    app.scan().await?;
    assert_eq!(app.unread().await?, []);
    let whole = indeed(true, 1, read(1, 0, Value::Null));
    assert_eq!(app.job_boards().await?, whole);
    let jobs = app.whole("all").await?;
    let [job] = &jobs[..] else {
        return Err(format!("{jobs:#?}").into());
    };
    let loop_area = "Chicago, IL 60606 (The Loop area), United States";
    assert_eq!(job["location"], loop_area, "1 line of 2");
    app.turn("indeed", false).await?;
    let asked = app.pages_asked().len();
    app.scan().await?;
    assert_eq!(app.pages_asked().len(), asked, "no site of it");
    assert_eq!(app.job_boards().await?, indeed(false, 1, Value::Null));
    app.close().await
}

/// `linkedin` is a board that the app can't read yet.
#[tokio::test]
async fn r5_40_only_a_job_board_that_the_app_reads_can_be_turned_off() -> Outcome {
    let app = App::in_chrome(&["naukri"], |_| reply(404, &[], b"")).await?;
    for unknown in ["greenhouse", "rss", "linkedin", "monster", "Naukri", ""] {
        let refused = app.turn(unknown, false).await;
        assert!(
            refused.is_err_and(|error| error.code() == ErrorCode::BoardUnknown),
            "{unknown}"
        );
    }
    app.turn("naukri", false).await?;
    app.close().await
}

#[tokio::test]
async fn r5_39_the_app_names_the_job_boards_of_each_wanted_country_that_it_cant_read_yet() -> Outcome
{
    let ships = |_| Ok(&*shipped()?.rows.leak());
    let app = App::on_boards(TempDir::new()?, ships, |_| reply(404, &[], b"no")).await?;
    let missing = async || -> Result<Value, CoreError> {
        Ok(app.call("sources.list", json!({})).await?["missing"].clone())
    };
    assert_eq!(missing().await?, json!([]), "no country is known");
    app.call("settings.update", json!({ "country": "AU" }))
        .await?;
    app.call("prefs.save", json!({ "places": [] })).await?;
    let australia = json!({ "country": "AU", "boards": ["linkedin", "seek"] });
    assert_eq!(missing().await?, json!([australia]), "where the user lives");
    app.call("settings.update", json!({ "country": "BG" }))
        .await?;
    let bulgaria = json!({ "country": "BG", "boards": ["linkedin"] });
    assert_eq!(missing().await?, json!([bulgaria]), "Indeed has no site");
    app.call("prefs.save", pune()).await?;
    let india = json!({ "country": "IN", "boards": ["linkedin"] });
    assert_eq!(missing().await?, json!([india]), "the places come first");
    let new_york = place(5_128_581, "New York City", "city");
    let places = [pune(), london(), berlin(), new_york, bengaluru()];
    let places: Vec<_> = places.iter().map(|wanted| &wanted["places"][0]).collect();
    app.call("prefs.save", json!({ "places": places })).await?;
    let britain = ["adzuna", "cvlibrary", "cwjobs", "linkedin", "totaljobs"];
    assert_eq!(
        missing().await?,
        json!([
            india,
            { "country": "GB", "boards": britain },
            { "country": "DE", "boards": ["linkedin", "stepstone"] },
            { "country": "US", "boards": ["linkedin"] },
        ]),
        "in the order of the places, each country once"
    );
    app.close().await
}

#[tokio::test]
async fn r5_40_the_jobs_of_a_board_in_chrome_stay_open_while_it_is_off() -> Outcome {
    let app = App::in_chrome(&["xing"], xing).await?;
    app.look_for("Software Engineer", berlin()).await?;
    app.scan().await?;
    let (jobs, asked) = (app.whole("all").await?, app.pages_asked().len());
    assert_eq!(jobs.len(), 2);
    app.turn("xing", false).await?;
    app.seam.move_wall(2 * DAY);
    assert_eq!(last(&app.scan().await?, "state"), "succeeded");
    assert_eq!(app.pages_asked().len(), asked);
    assert_eq!(app.whole("all").await?, jobs);
    assert_eq!(app.whole("closed").await?, Vec::<Value>::new());
    assert_eq!(app.job_boards().await?[0]["in_list"], 2);
    app.close().await
}

#[tokio::test]
async fn r5_40_a_scan_that_runs_keeps_a_board_in_chrome_that_the_user_turns_off() -> Outcome {
    let bell = Arc::new(Notify::new());
    let rung = bell.clone();
    let app = App::in_chrome(&["xing"], move |request| match xing(request) {
        Answer::Whole(page) if request.path.ends_with("&page=1") => {
            Answer::After(rung.clone(), page)
        }
        answer => answer,
    })
    .await?;
    app.look_for("Software Engineer", berlin()).await?;
    let mut seen = app.server.seen.subscribe();
    let is_search = |page: &server::Request| page.path.ends_with("&page=1");
    let (events, turned) = tokio::join!(app.scan(), async {
        seen.wait_for(|seen| seen.iter().any(is_search)).await?;
        app.turn("xing", false).await?;
        bell.notify_one();
        Ok::<_, Box<dyn Error>>(())
    });
    turned?;
    assert_eq!(last(&events?, "state"), "succeeded");
    assert_eq!(app.whole("all").await?.len(), 2);
    let asked = app.pages_asked().len();
    app.scan().await?;
    assert_eq!(app.pages_asked().len(), asked);
    app.close().await
}

/// The store of the last version that had no switch holds a job of XING. The user turns XING off after the update.
#[tokio::test]
async fn r5_40_an_update_keeps_the_jobs_of_a_board_and_the_next_one_keeps_it_off() -> Outcome {
    let folder = TempDir::new()?;
    let mut versions = MIGRATIONS.iter();
    let switch = versions.position(|version| version.contains("boards_off"));
    let old = Store::open_with(folder.path(), &MIGRATIONS[..switch.ok_or("no switch")?])?;
    let keep = |db: &findsyoujobs_store::Connection| {
        Ok(db.execute(
            "INSERT INTO jobs (id, canonical_url, title, company, location_text, description, source, board_url,
                origin, ingested_at, feed_since)
            VALUES ('1', 'https://www.xing.com/jobs/berlin-software-engineer-1', 'Software Engineer', 'Korsch AG',
                'Berlin', ?1, 'xing', 'https://www.xing.com/jobs', 'scan', ?2, ?2)",
            (DUTIES, RECORDED - DAY),
        )?)
    };
    old.write(keep).await?;
    old.close()?;

    let app = App::on_boards(folder, |port| rows(&["xing"], port), xing).await?;
    app.look_for("Software Engineer", berlin()).await?;
    let jobs = app.whole("all").await?;
    assert_eq!(jobs[0]["company"], "Korsch AG");
    assert_eq!(app.job_boards().await?[0]["is_enabled"], true);
    app.turn("xing", false).await?;
    app.scan().await?;
    assert_eq!(app.whole("all").await?, jobs);
    assert_eq!(app.pages_asked(), Vec::<String>::new());
    app.close().await?;
    app.ctx.store.close()?;

    let next = [
        MIGRATIONS,
        &["CREATE TABLE of_the_next_version (id INTEGER)"],
    ]
    .concat();
    let next = Store::open_with(app.folder.path(), &next)?;
    let kept = |db: &_| Ok((sources::turned_off(db)?, jobs::open_titles(db)?));
    let (off, titles) = next.read(kept).await?;
    assert_eq!(Vec::from_iter(off), ["xing"]);
    assert_eq!(titles, ["Software Engineer"]);
    Ok(next.close()?)
}

#[tokio::test]
async fn the_app_finds_a_left_out_job_by_its_title_and_reads_its_text() -> Outcome {
    let app = App::in_chrome(&["reed"], |request| recorded(request, REED)).await?;
    let leeds = place(2_644_688, "Leeds", "city");
    app.look_for("Software Engineer", leeds).await?;
    app.scan().await?;
    let left_out = app.first_in("left_out").await?;
    assert_eq!(left_out["misses"], "place");
    assert_eq!(left_out["description"], "");
    app.turn("reed", false).await?;
    let before = app.pages_asked().len();
    let id = json!({ "id": left_out["id"] });
    let read = app.call("jobs.read", id).await?;
    assert!(says(&read, "RESTful APIs and microservices"), "{read}");
    let asked = app.pages_asked().split_off(before);
    let search = "/jobs?keywords=AI+Software+Engineer+-+Investment+Management+C%23%2F.Net+-+Angular&location=\
                  &dateCreatedOffSet=lastweek&pageno=1";
    assert_eq!(asked[0], search);
    app.close().await
}

#[tokio::test]
async fn a_scan_reads_naukri() -> Outcome {
    let app = App::in_chrome(&["naukri"], |request| {
        let list = match request.path.ends_with("&pageNo=1") {
            true => "naukri.html",
            false => "naukri-none.html",
        };
        recorded(
            request,
            &[("/jobs", list), ("/job-listings-", "naukri-detail.html")],
        )
    })
    .await?;
    app.look_for("Software Engineer", bengaluru()).await?;
    app.scan().await?;
    assert_eq!(app.unread().await?, []);
    let jobs = app.whole("all").await?;
    assert_eq!(jobs.len(), 3);
    for job in &jobs {
        assert_eq!(job["title"], "Custom Software Engineer");
        assert_eq!(job["company"], "Accenture");
        assert_eq!(job["location"], "Bengaluru, India");
        assert_eq!(job["posted_at"], RECORDED - DAY);
        assert!(says(job, "15 years full time education"), "{job}");
    }
    let mut asked = app.pages_asked();
    asked.retain(|path| path.starts_with("/jobs"));
    let search = "/jobs?k=Software+Engineer&l=Bengaluru&pageNo=";
    assert_eq!(asked, [format!("{search}1"), format!("{search}2")]);
    app.close().await
}

#[tokio::test]
async fn a_scan_reads_instahyre_whose_heading_holds_the_company_and_the_title() -> Outcome {
    let app = App::in_chrome(&["instahyre"], |request| {
        let pages = [
            ("/search-jobs", "instahyre.html"),
            ("/job-", "instahyre-detail.html"),
        ];
        recorded(request, &pages)
    })
    .await?;
    app.look_for("Software Engineer", bengaluru()).await?;
    let report = app.report().await?;
    assert_eq!(report["failure"], Value::Null, "{report}");
    assert_eq!(report["fetched"], 3, "1 has another title");
    let jobs = app.whole("all").await?;
    let [staff, senior] = &jobs[..] else {
        return Err(format!("{jobs:#?}").into());
    };
    assert_eq!(staff["title"], "Principal / Staff Software Engineer");
    assert_eq!(staff["company"], "Nykaa");
    assert_eq!(staff["location"], "Bangalore, Noida, India");
    assert_eq!(staff["posted_at"], Value::Null);
    assert!(says(staff, "barge-in"), "{staff}");
    assert_eq!(senior["company"], "InCred Financial Services");
    assert_eq!(app.searches().len(), 1, "it has no address for page 2");
    app.close().await
}

/// The recording shows the first job beside the results.
#[tokio::test]
async fn a_scan_reads_foundit_beside_its_results() -> Outcome {
    let list = |request: &server::Request| recorded(request, &[("/srp/results", "foundit.html")]);
    let app = App::in_chrome(&["foundit"], list).await?;
    app.look_for("Custom Software Engineer", bengaluru())
        .await?;
    let report = app.report().await?;
    assert_eq!(report["failure"], Value::Null, "{report}");
    assert_eq!(report["fetched"], 3, "2 have another title");
    let job = app.first_in("all").await?;
    let job = app.call("jobs.get", json!({ "id": job["id"] })).await?;
    assert_eq!(job["company"], "Accenture");
    assert_eq!(job["location"], "Bengaluru, India");
    assert_eq!(job["posted_at"], RECORDED - 10 * 60 * 60 * 1_000);
    assert!(says(&job, "Playwright"), "{job}");
    let port = app.server.address.port();
    let link = format!("http://foundit.localhost:{port}/job/70503022");
    assert_eq!(job["url"], link);
    assert_eq!(app.searches().len(), 1, "it has no address for page 2");
    app.close().await
}

/// The recording shows the first job beside the results.
#[tokio::test]
async fn a_scan_reads_glassdoor_beside_its_results() -> Outcome {
    let app = App::in_chrome(&["glassdoor"], |request| {
        let list = match request.path.contains("_IP1.htm") {
            true => "glassdoor.html",
            false => "glassdoor-none.html",
        };
        recorded(request, &[("/Job/", list)])
    })
    .await?;
    app.look_for("Software Engineer", bengaluru()).await?;
    app.scan().await?;
    assert_eq!(app.unread().await?, []);
    let job = app.first_in("all").await?;
    let job = app.call("jobs.get", json!({ "id": job["id"] })).await?;
    assert_eq!(job["company"], "Cisco");
    assert_eq!(job["location"], "Bengaluru, India");
    assert_eq!(job["pay"]["max"], 1_000_000);
    assert_eq!(job["posted_at"], RECORDED - 6 * DAY);
    assert!(says(&job, "Webex Developer Platform"), "{job}");
    let port = app.server.address.port();
    let link = "job-listing/-JV.htm?jl=1010362731432";
    assert_eq!(
        job["url"],
        format!("http://glassdoor.localhost:{port}/{link}")
    );
    let search = "/Job/Software%20Engineer-jobs-SRCH_IC2940587_KO0,17_IP";
    let asked = app.pages_asked();
    assert_eq!(
        asked,
        [1, 2].map(|page| format!("{search}{page}.htm?fromAge=7"))
    );
    app.close().await
}

/// The recording shows the first job beside the results.
#[tokio::test]
async fn a_scan_reads_glassdoor_in_the_united_states() -> Outcome {
    let app = App::in_chrome(&["glassdoor US"], |request| {
        let list = match request.path.contains("_IP1.htm") {
            true => "glassdoor-us.html",
            false => "glassdoor-none.html",
        };
        recorded(request, &[("/Job/", list)])
    })
    .await?;
    let new_york = place(5_128_581, "New York City", "city");
    app.look_for("Software Engineer", new_york).await?;
    app.scan().await?;
    assert_eq!(app.unread().await?, []);
    let jobs = app.whole("all").await?;
    let [job] = &jobs[..] else {
        return Err(format!("{jobs:#?}").into());
    };
    assert_eq!(job["title"], "Software Engineer II - Full Stack");
    assert_eq!(job["company"], "Deloitte");
    assert_eq!(job["location"], "New York, NY, United States");
    assert_eq!(job["pay"]["text"], "$87K - $2L (Employer provided)");
    assert_eq!(job["pay"]["max"], 250_000);
    assert_eq!(job["pay"]["currency"], "USD");
    assert_eq!(job["posted_at"], RECORDED - 5 * DAY);
    assert!(says(job, "Engineering as a Service team"), "{job}");
    let port = app.server.address.port();
    let link = "job-listing/-JV.htm?jl=1010364107308";
    assert_eq!(
        job["url"],
        format!("http://www.glassdoor.localhost:{port}/{link}")
    );
    app.close().await
}

/// Glassdoor marks the text of this job with `jlid=1010366068122:structure_id=511`.
#[tokio::test]
async fn a_job_of_glassdoor_with_a_second_number_behind_its_id_gets_its_text() -> Outcome {
    let app = App::in_chrome(&["glassdoor US"], |request| {
        let list = match request.path.contains("_IP1.htm") {
            true => "glassdoor-structure.html",
            false => "glassdoor-none.html",
        };
        recorded(request, &[("/Job/", list)])
    })
    .await?;
    let united_states = place(6_252_001, "United States", "country");
    app.look_for("Software Engineer", united_states).await?;
    app.scan().await?;
    assert_eq!(app.unread().await?, []);
    let jobs = app.whole("all").await?;
    let [job] = &jobs[..] else {
        return Err(format!("{jobs:#?}").into());
    };
    assert_eq!(job["title"], "Staff Software Engineer");
    assert!(says(job, "Visa Resolve Online"), "{job}");
    app.close().await
}

/// Each recording shows the job of the last click beside the same results. The site hides 1 result, whose id is no job.
#[tokio::test]
async fn a_scan_reads_each_job_of_indeed_beside_its_results() -> Outcome {
    let app = App::in_chrome(&["indeed"], |request| recorded(request, INDEED)).await?;
    app.look_for("Software Engineer", bengaluru()).await?;
    let report = app.report().await?;
    assert_eq!(report["failure"], Value::Null, "{report}");
    assert_eq!(report["fetched"], 3, "without the hidden one");
    let jobs = app.whole("all").await?;
    let [lowes, cisco] = &jobs[..] else {
        return Err(format!("{jobs:#?}").into());
    };
    assert_eq!(lowes["company"], "Lowe's");
    assert_eq!(lowes["location"], "Bengaluru, Karnataka, India");
    assert!(says(lowes, "Lowe's offers an ultramodern"), "{lowes}");
    assert_eq!(cisco["company"], "Cisco Systems");
    assert!(says(cisco, "Webex Developer Platform"), "{cisco}");
    let port = app.server.address.port();
    let link = format!("http://indeed.localhost:{port}/viewjob?jk=199898564eddf28a");
    assert_eq!(cisco["url"], link);
    app.close().await
}

/// The results of Indeed have a name here that the row does not know, and its box for no result is not there.
#[tokio::test]
async fn a_page_of_indeed_that_shows_neither_a_result_nor_that_there_is_none_is_not_read() -> Outcome
{
    let app = App::in_chrome(&["indeed", "reed"], |request| {
        if request.host.starts_with("reed") {
            return recorded(request, &[("/jobs", "reed-none.html")]);
        }
        let results = recorded(request, INDEED);
        with_words(results, "job_seen_beacon", "job-seen-beacon")
    })
    .await?;
    let places = json!({ "places": [bengaluru()["places"][0], london()["places"][0]] });
    app.look_for("Software Engineer", places).await?;
    app.report_past("/jobs?q=", 2).await?;
    let port = app.server.address.port();
    let indeed = format!("http://indeed.localhost:{port}/jobs");
    let late = [(indeed, "board_timed_out".to_owned())];
    assert_eq!(app.unread().await?, late);
    app.close().await
}

/// The site sends the whole recording and never ends its answer.
#[tokio::test]
async fn a_page_of_results_that_never_ends_its_load_gives_its_jobs() -> Outcome {
    let endless = |request: &server::Request| {
        let page = recorded(request, INDEED);
        match with_words(page, "content-length", "without-length") {
            Answer::Whole(page) => Answer::Stuck(page, Arc::default()),
            held => held,
        }
    };
    let app = App::in_chrome(&["indeed"], endless).await?;
    app.look_for("Software Engineer", bengaluru()).await?;
    let (mut seen, mut waits) = (app.server.seen.subscribe(), app.seam.waits());
    let mut report = pin!(app.report());
    let is_asked =
        |seen: &Vec<server::Request>| seen.iter().any(|one| one.path.starts_with("/jobs"));
    let waits_for_the_end = async {
        seen.wait_for(is_asked).await?;
        waits.wait_for(|waits| waits.contains(&LOAD_END)).await?;
        Ok::<_, Box<dyn Error>>(())
    };
    tokio::select! {
        report = &mut report => return Err(format!("it did not wait: {report:?}").into()),
        waits = waits_for_the_end => waits?,
    }
    let early = Clock::start(0).within(A_WHILE, &mut report).await;
    assert!(early.is_err(), "it did not wait: {early:?}");
    app.seam.run(LOAD_END);
    let report = Clock::start(0).within(Deadline::PAGE_LOAD, report).await;
    let report = report.map_err(|_| "it still waits for the end of the load")??;
    assert_eq!(report["failure"], Value::Null, "{report}");
    let jobs = app.whole("all").await?;
    let [lowes, cisco] = &jobs[..] else {
        return Err(format!("{jobs:#?}").into());
    };
    assert!(says(lowes, "Lowe's offers an ultramodern"), "{lowes}");
    assert!(says(cisco, "Webex Developer Platform"), "{cisco}");
    app.close().await
}

/// The recording shows the first job beside the results, whatever the app clicks.
#[tokio::test]
async fn a_scan_reads_a_job_of_indeed_in_japan_which_shows_it_in_a_box_of_its_own() -> Outcome {
    let page = |request: &server::Request| recorded(request, &[("/", "indeed-jp.html")]);
    let app = App::in_chrome(&["indeed JP"], page).await?;
    let tokyo = place(1_850_147, "Tokyo", "city");
    app.look_for("Software Engineer", tokyo).await?;
    app.scan().await?;
    assert_eq!(app.unread().await?, []);
    let jobs = app.whole("all").await?;
    let [job] = &jobs[..] else {
        return Err(format!("{jobs:#?}").into());
    };
    assert_eq!(job["title"], "Software Engineer, Data Platform");
    assert!(says(job, "SmartNews is a leading global"), "{job}");
    app.close().await
}

#[tokio::test]
async fn a_job_beside_the_results_never_gets_the_text_of_the_one_before_it() -> Outcome {
    let same = |request: &server::Request| recorded(request, &[("/", "indeed.html")]);
    let app = App::in_chrome(&["indeed"], same).await?;
    app.look_for("Software Engineer", bengaluru()).await?;
    let report = app.report_past(INDEED[2].0, 2).await?;
    assert_eq!(report["failure"]["code"], "board_timed_out", "{report}");
    let jobs = app.whole("all").await?;
    let [lowes, cisco] = &jobs[..] else {
        return Err(format!("{jobs:#?}").into());
    };
    assert!(says(lowes, "Lowe's offers an ultramodern"), "{lowes}");
    assert_eq!(cisco["company"], "Cisco Systems");
    assert_eq!(cisco["description"], "");
    app.close().await
}

/// The test's clock stands still, so a scan that waits on it does not go on. India's site has 2 jobs, and the American
/// one has 1.
#[tokio::test]
async fn a_board_with_a_pace_gives_1_job_at_a_time_over_all_its_sites() -> Outcome {
    let paced = |port| {
        let mut rows = rows(&["indeed IN", "indeed US"], port)?.to_vec();
        for row in &mut rows {
            row.seconds_a_job = Some(7);
        }
        Ok(&*rows.leak())
    };
    let sites = |request: &server::Request| match request.host.starts_with("www") {
        true => recorded(request, &[("/", "indeed-us.html")]),
        false => recorded(request, INDEED),
    };
    let app = App::on_boards(TempDir::new()?, paced, sites).await?;
    let chicago = place(4_887_398, "Chicago", "city");
    let places = json!({ "places": [bengaluru()["places"][0], chicago["places"][0]] });
    app.look_for("Software Engineer", places).await?;
    let clicks = |seen: &[server::Request]| {
        let is_click = |request: &&server::Request| request.path.starts_with("/rc/clk");
        seen.iter().filter(is_click).count()
    };
    let mut seen = app.server.seen.subscribe();
    let mut report = pin!(app.report());
    for click in 1..=2 {
        tokio::select! {
            report = &mut report => return Err(format!("{report:?}").into()),
            asked = seen.wait_for(|seen| clicks(seen) == click) => drop(asked?),
        }
        let early = Clock::start(0).within(A_WHILE, &mut report).await;
        assert!(early.is_err(), "it did not wait: {early:?}");
        assert_eq!(clicks(&app.server.seen()), click);
        app.seam.run(Duration::from_secs(7));
    }
    assert_eq!(report.await?["failure"], Value::Null);
    assert_eq!(clicks(&app.server.seen()), 3);
    app.close().await
}

#[tokio::test]
async fn a_job_board_with_no_result_for_a_title_is_read() -> Outcome {
    let boards = ["foundit", "glassdoor", "indeed", "instahyre", "naukri"];
    let app = App::in_chrome(&boards, |request| {
        let name = request.host.split('.').next().unwrap_or_default();
        recorded(request, &[("/", &format!("{name}-none.html"))])
    })
    .await?;
    app.look_for("zzqx blorf", bengaluru()).await?;
    app.scan().await?;
    assert_eq!(app.unread().await?, []);
    assert_eq!(app.pages_asked().len(), boards.len());
    assert_eq!(app.jobs(json!({})).await?, Vec::<Value>::new());
    app.close().await
}

/// The first page that a test holds back until it rings the bell.
#[derive(Clone, Default)]
struct Hold(Arc<Notify>, Arc<AtomicBool>);

impl Hold {
    fn back(&self, page: Answer) -> Answer {
        match page {
            Answer::Whole(page) if !self.1.swap(true, atomic::Ordering::Relaxed) => {
                Answer::After(Arc::clone(&self.0), page)
            }
            page => page,
        }
    }
}

#[tokio::test]
async fn the_candidate_can_watch_the_page_that_a_scan_reads_and_not_control_it() -> Outcome {
    let (results, job) = (Hold::default(), Hold::default());
    let (held_results, held_job) = (results.clone(), job.clone());
    let app = App::in_chrome(&["reed"], move |request| {
        let page = recorded(request, REED);
        match request.path.starts_with(REED[0].0) {
            true => held_job.back(page),
            false if request.path.starts_with("/jobs?") => held_results.back(page),
            false => page,
        }
    })
    .await?;
    app.look_for("AI Software Engineer", london()).await?;
    let mut events = app.ctx.events.subscribe();
    let mut ends = app.ctx.events.subscribe();
    let asked = app.call("scan.run", json!({})).await?;

    let reads =
        |what: &'static str| move |steps: &Value| steps["boards"][0]["reading"]["what"] == what;
    let steps = app.steps_at(&mut events, reads("results")).await?;
    let board = &steps["boards"][0];
    assert_eq!(
        (&board["source"], &board["state"]),
        (&json!("reed"), &json!("now"))
    );
    assert_eq!(board["reading"]["title"], "AI Software Engineer");
    assert_eq!(board["country"], "GB");
    assert_eq!(steps["companies"]["total"], 0);
    let asks_for = |path: &'static str| {
        let mut seen = app.server.seen.subscribe();
        async move {
            let is_there = |request: &server::Request| request.path.starts_with(path);
            seen.wait_for(|seen| seen.iter().any(is_there))
                .await
                .map(drop)
        }
    };
    Clock::start(0).within(HANGS, asks_for("/jobs?")).await??;
    let live = app.call("browser.pages", json!({})).await?;
    assert_eq!(live["pages"], json!([]), "the page shows nothing yet");
    results.0.notify_one();
    Clock::start(0).within(HANGS, asks_for(REED[0].0)).await??;
    let steps = app.steps_at(&mut events, reads("job")).await?;
    let title = steps["boards"][0]["reading"]["title"]
        .as_str()
        .unwrap_or_default();
    assert!(title.contains("AI Software Engineer"), "{title}");

    let live = app.call("browser.pages", json!({})).await?["pages"].take();
    assert_eq!(live.as_array().map(Vec::len), Some(1), "{live}");
    assert_eq!(live[0]["board"], board["url"]);
    assert_eq!(live[0]["application_id"], Value::Null);
    let page = &live[0]["id"];
    for (action, input) in [
        ("browser.take_control", json!({ "page": page })),
        ("browser.pause", json!({ "page": page, "is_on": true })),
    ] {
        let refused = app.call(action, input).await.map_err(|error| error.code());
        assert_eq!(refused, Err(ErrorCode::InvalidInput), "{action}");
    }
    let click = json!({ "type": "text", "text": "a" });
    let typed = app.call("browser.input", json!({ "page": page, "events": [click] }));
    assert!(typed.await.is_err());
    let after = app.call("browser.pages", json!({})).await?["pages"].take();
    assert_eq!(
        after, live,
        "nothing that the candidate asked for reached it"
    );
    assert!(app.dispatcher.frames().borrow().is_none(), "nobody watches");

    job.0.notify_one();
    let report = app
        .report_of(&ended(&mut ends, &asked["id"]).await?)
        .await?;
    let board = app.steps().await?["boards"][0].take();
    assert_eq!(board["state"], "done");
    assert_eq!(board["new_jobs"], report["inserted"]);
    assert_ne!(board["new_jobs"], 0);
    assert_eq!(
        (&board["reading"], &board["at"]),
        (&Value::Null, &json!(RECORDED))
    );
    let live = app.call("browser.pages", json!({})).await?;
    assert_eq!(live["pages"], json!([]), "the page goes with its scan");
    app.close().await
}

/// The scan reads 8 boards at once. The first one fails at its second page of results, and waits for its second turn
/// while the other 8 hang.
#[tokio::test]
async fn the_page_of_a_read_that_failed_is_not_live_while_its_board_waits() -> Outcome {
    let names = [&["reed"][..], &["xing"; 8]].concat();
    let app = App::in_chrome(&names, |request| match &request.path {
        _ if request.host.starts_with("xing") => Answer::After(Arc::default(), Vec::new()),
        path if path.ends_with("&pageno=2") => reply(503, &[], b"later"),
        _ => reed_on_2_pages(request),
    })
    .await?;
    let places = json!({ "places": [berlin()["places"][0], london()["places"][0]] });
    app.look_for("Software Developer", places).await?;
    let mut events = app.ctx.events.subscribe();
    let mut ends = app.ctx.events.subscribe();
    let asked = app.call("scan.run", json!({})).await?;
    let reed_is = |state: &'static str| {
        move |steps: &Value| {
            let mut boards = steps["boards"].as_array().into_iter().flatten();
            boards.any(|board| board["source"] == "reed" && board["state"] == state)
        }
    };
    app.steps_at(&mut events, reed_is("now")).await?;
    let waits = app.steps_at(&mut events, reed_is("waiting")).await?;
    let boards = waits["boards"].as_array().into_iter().flatten();
    let found: u64 = boards.filter_map(|board| board["new_jobs"].as_u64()).sum();
    assert_ne!(found, 0, "the page loaded before it failed");
    let live = app.call("browser.pages", json!({})).await?;
    let mut pages = live["pages"].as_array().into_iter().flatten();
    assert!(
        pages.all(|page| !page["board"].to_string().contains("reed")),
        "{live}"
    );
    app.call("operations.cancel", json!({ "id": asked["id"] }))
        .await?;
    ended(&mut ends, &asked["id"]).await?;
    app.close().await
}

#[tokio::test]
async fn a_job_board_that_refuses_the_app_is_never_done() -> Outcome {
    let refuses = |_: &server::Request| reply(403, &[], b"no");
    let app = App::in_chrome(&["indeed DE", "indeed US"], refuses).await?;
    app.look_for("Engineer", berlin()).await?;
    let report = app.report().await?;
    let boards = app.steps().await?["boards"].take();
    assert_eq!(boards.as_array().map(Vec::len), Some(1), "{boards}");
    assert_eq!(boards[0]["country"], "DE");
    assert_eq!(boards[0]["state"], "failed");
    assert_eq!(boards[0]["failure"], report["failure"]["code"]);
    assert_eq!(boards[0]["new_jobs"], 0);
    app.close().await
}
