//! The 2 identities of the app's Chrome (`coding-agent/specs/09-browser.md`, R9.3).

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::sync::Arc;

use findsyoujobs_core::browser::{BrowserError, Host, Identity, Jar, Screen, Tab, installed_at};
use serde_json::{Value, json};
use tempfile::TempDir;

use crate::chrome_clock::chrome_clock;
use crate::rig::{Outcome, Rig, read, refused};
use crate::waits::{Failure, MINUTE, within};

/// The main display of a 16-inch MacBook Pro.
const DISPLAY: Screen = Screen {
    width: 3456,
    height: 2234,
    scale: 2.0,
};
const LOOKS: &str = "(async () => {
    const { installing } = await navigator.serviceWorker.register('/agent.js');
    while (installing.state !== 'activated') {
        await new Promise((changed) => (installing.onstatechange = changed));
    }
    const { port1, port2 } = new MessageChannel();
    const worker = await new Promise((answer) => {
        port1.onmessage = ({ data }) => answer(data);
        installing.postMessage('who are you', [port2]);
    });
    return {
        driven: navigator.webdriver,
        headless: [navigator.userAgent, worker].map((agent) => agent.includes('Headless')),
        screen: [screen.width, screen.height, devicePixelRatio],
        window: [outerWidth, outerHeight],
        has_a_bar: outerHeight > innerHeight,
    };
})()";

async fn rig() -> Result<Rig, Failure> {
    let rig = Rig::start().await?;
    rig.host()?.is_on(DISPLAY);
    Ok(rig)
}

async fn looks(tab: &Tab) -> Result<Value, Failure> {
    read(tab, LOOKS).await
}

fn like_the_users_own() -> Value {
    json!({
        "driven": false,
        "headless": [false, false],
        "screen": [1728, 1117, 2],
        "window": [1440, 900],
        "has_a_bar": true,
    })
}

#[tokio::test]
async fn a_page_reads_a_headless_chrome_until_the_app_shows_it_the_users_own() -> Outcome {
    let rig = rig().await?;
    let tab = rig.at(Jar::Clean, "blur.html").await?;
    let headless = looks(&tab).await?;
    assert_eq!(headless["driven"], json!(true));
    assert_eq!(headless["headless"], json!([true, true]));
    assert_eq!(headless["screen"], json!([800, 600, 1]));
    drop(tab);
    let host = rig.host()?;
    within(MINUTE, host.set_identity(Identity::Chrome)).await??;
    let tab = rig.at(Jar::Clean, "blur.html").await?;
    assert_eq!(looks(&tab).await?, like_the_users_own());
    within(MINUTE, tab.close()).await??;
    let running = rig.chromes("chrome")?;
    within(MINUTE, host.set_identity(Identity::Chrome)).await??;
    assert_eq!(rig.chromes("chrome")?, running, "it has that identity");
    within(MINUTE, host.close()).await?;
    let again = rig.at(Jar::Clean, "blur.html").await?;
    assert_eq!(looks(&again).await?, like_the_users_own());
    drop(again);
    within(MINUTE, host.set_identity(Identity::Headless)).await??;
    within(MINUTE, host.close()).await?;
    let back = rig.at(Jar::Clean, "blur.html").await?;
    assert_eq!(looks(&back).await?["headless"], json!([true, true]));
    Ok(())
}

#[tokio::test]
async fn a_window_is_no_larger_than_the_display() -> Outcome {
    let rig = Rig::start().await?;
    let host = rig.host()?;
    host.is_on(Screen {
        width: 2560,
        height: 1600,
        scale: 2.0,
    });
    within(MINUTE, host.set_identity(Identity::Chrome)).await??;
    let looks = looks(&rig.at(Jar::Clean, "blur.html").await?).await?;
    assert_eq!(looks["screen"], json!([1280, 800, 2]));
    assert_eq!(looks["window"], json!([1280, 800]));
    Ok(())
}

#[tokio::test]
async fn a_switch_lets_open_tabs_finish_and_opens_the_next_one_in_the_new_chrome() -> Outcome {
    let rig = rig().await?;
    let first = rig.at(Jar::Profile, "blur.html").await?;
    let second = rig.at(Jar::Clean, "blur.html").await?;
    read(&first, "document.cookie = 'who=asha; max-age=3600'").await?;
    let agent = "navigator.userAgent.includes('Headless')";
    let finish = async {
        assert_eq!(read(&first, agent).await?, json!(true));
        within(MINUTE, first.close()).await??;
        assert_eq!(read(&second, agent).await?, json!(true));
        within(MINUTE, second.close()).await??;
        Ok::<_, Failure>(())
    };
    let host = rig.host()?;
    let (switched, next, finished) = tokio::join!(
        within(MINUTE, host.set_identity(Identity::Chrome)),
        rig.at(Jar::Profile, "blur.html"),
        finish,
    );
    finished?;
    switched??;
    let next = next?;
    assert_eq!(read(&next, agent).await?, json!(false));
    assert_eq!(read(&next, "document.cookie").await?, json!("who=asha"));
    assert_eq!(rig.chromes("chrome")?.len(), 1);
    Ok(())
}

#[tokio::test]
async fn a_quit_does_not_wait_for_a_switch_that_waits_for_a_tab() -> Outcome {
    let rig = rig().await?;
    let tab = rig.at(Jar::Profile, "blur.html").await?;
    let host = rig.host()?;
    tokio::select! {
        biased;
        switched = host.set_identity(Identity::Chrome) => {
            return Err(format!("the switch did not wait for the tab: {switched:?}").into());
        }
        quit = within(MINUTE, host.close()) => quit?,
    }
    assert_eq!(rig.chromes("chrome")?, Vec::<String>::new());
    drop(tab);
    Ok(())
}

#[tokio::test]
async fn without_a_display_the_app_shows_no_site_the_users_own_chrome() -> Outcome {
    let rig = Rig::start().await?;
    let host = rig.host()?;
    let refusal = refused(host.set_identity(Identity::Chrome)).await?;
    assert_eq!(refusal.code(), "identity_not_applied");
    assert!(matches!(refusal, BrowserError::IdentityNotApplied { .. }));
    let tab = rig.at(Jar::Clean, "blur.html").await?;
    assert_eq!(read(&tab, "navigator.webdriver").await?, json!(true));
    Ok(())
}

#[tokio::test]
async fn a_chrome_that_keeps_its_own_user_agent_does_not_pass_for_the_users_own() -> Outcome {
    let installed = installed_at().into_iter().find(|chrome| chrome.is_file());
    let installed = installed.ok_or("this computer has no Chrome")?;
    let data = TempDir::with_prefix("findsyoujobs-host-test-")?;
    let deaf = data.path().join("deaf");
    let script = format!(
        "#!/bin/sh\nfor flag; do\n  shift\n  case \"$flag\" in\n    --user-agent=*) ;;\n    *) set -- \"$@\" \"$flag\" ;;\n  esac\ndone\nexec \"{}\" \"$@\"\n",
        installed.display()
    );
    fs::write(&deaf, script)?;
    fs::set_permissions(&deaf, fs::Permissions::from_mode(0o755))?;
    let host = Host::new(vec![deaf], data.path(), Arc::new(chrome_clock(0).0));
    host.is_on(DISPLAY);
    let refusal = refused(host.set_identity(Identity::Chrome)).await?;
    assert_eq!(refusal.code(), "identity_not_applied");
    let tab = within(MINUTE, host.open(Jar::Clean)).await??;
    assert_eq!(read(&tab, "navigator.webdriver").await?, json!(true));
    within(MINUTE, tab.close()).await??;
    within(MINUTE, host.close()).await
}
