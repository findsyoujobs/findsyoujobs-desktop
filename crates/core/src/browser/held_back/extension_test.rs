use serde_json::{from_value, json};

use super::*;

/// The extension "Google Docs Offline" that Chrome installs by itself sent this, as Chrome told it.
#[test]
fn r9_16_the_list_leaves_out_what_an_extension_asks_for() -> Result<(), serde_json::Error> {
    let report = |origin: &str| {
        from_value::<RequestPaused>(json!({
            "requestId": "interception-job-1.0",
            "request": {
                "url": "https://docs.google.com/offline/extension/report?v=1&optin=unknown",
                "method": "POST",
                "headers": { "Accept": "*/*", "Origin": origin },
            },
            "resourceType": "XHR",
        }))
    };
    let gate = Gate::default();
    gate.begins("Resume/CV");
    gate.writes(["", "Li"]);
    let of_the_extension = report("chrome-extension://ghbmnnjooekpmoecnnnilnnbdlolhkhi")?;
    assert!(gate.refuses(&of_the_extension), "it went out");
    assert_eq!(gate.held_back(), []);
    let of_a_google_form = report("https://docs.google.com")?;
    assert!(gate.refuses(&of_a_google_form), "it went out");
    let held_back = gate.held_back();
    let paths: Vec<_> = held_back.iter().map(|one| one.path.as_str()).collect();
    assert_eq!(paths, ["/offline/extension/report"]);
    Ok(())
}
