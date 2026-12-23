use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

use tauri::test::{MockRuntime, mock_builder};
use tauri::utils::assets::{AssetKey, AssetsIter, CspHash};
use tauri::{App, Assets};

type Outcome = Result<(), Box<dyn Error>>;
type Policy = BTreeMap<String, BTreeSet<String>>;

struct OnePage;

impl Assets<MockRuntime> for OnePage {
    fn get(&self, key: &AssetKey) -> Option<Cow<'_, [u8]>> {
        (key.as_ref() == "/index.html").then_some(Cow::Borrowed(b"<!doctype html><html></html>"))
    }

    fn iter(&self) -> Box<AssetsIter<'_>> {
        Box::new(std::iter::empty())
    }

    fn csp_hashes(&self, _html_path: &AssetKey) -> Box<dyn Iterator<Item = CspHash<'_>> + '_> {
        Box::new(std::iter::empty())
    }
}

fn served_policy() -> Result<Policy, Box<dyn Error>> {
    let mut context = tauri::generate_context!(test = true);
    context.set_assets(Box::new(OnePage));
    context.config_mut().build.dev_url = None;
    let app: App<MockRuntime> = mock_builder().build(context)?;
    let page = app
        .asset_resolver()
        .get("index.html".into())
        .ok_or("the app serves no index.html")?;
    let header = page
        .csp_header()
        .ok_or("the app serves its page with no content security policy")?;
    Ok(header
        .split(';')
        .filter_map(|directive| {
            let mut words = directive.split_whitespace().map(str::to_owned);
            Some((words.next()?, words.collect()))
        })
        .collect())
}

fn sources(policy: &Policy, directive: &str) -> Result<BTreeSet<String>, Box<dyn Error>> {
    Ok(policy
        .get(directive)
        .or_else(|| policy.get("default-src"))
        .ok_or(format!(
            "the policy has neither {directive} nor default-src"
        ))?
        .clone())
}

fn only(source: &str) -> BTreeSet<String> {
    BTreeSet::from([source.to_owned()])
}

#[test]
fn r1_10_the_page_runs_no_inline_script_no_eval_and_no_remote_script() -> Outcome {
    let policy = served_policy()?;
    for directive in ["script-src", "worker-src"] {
        let allowed = sources(&policy, directive)?;
        for refused in ["'unsafe-inline'", "'unsafe-eval'", "'wasm-unsafe-eval'"] {
            assert!(!allowed.contains(refused), "{directive} allows {refused}");
        }
    }
    assert_eq!(sources(&policy, "script-src")?, only("'self'"));
    Ok(())
}

#[test]
fn r1_10_the_page_loads_styles_and_images_only_from_the_app() -> Outcome {
    let policy = served_policy()?;
    assert_eq!(sources(&policy, "style-src")?, only("'self'"));
    assert_eq!(sources(&policy, "img-src")?, only("'self'"));
    Ok(())
}

#[test]
fn r1_11_the_page_loads_fonts_only_from_the_app() -> Outcome {
    assert_eq!(sources(&served_policy()?, "font-src")?, only("'self'"));
    Ok(())
}

#[test]
fn r1_10_the_page_connects_only_to_the_core() -> Outcome {
    assert_eq!(
        sources(&served_policy()?, "connect-src")?,
        BTreeSet::from(["ipc:".to_owned(), "http://ipc.localhost".to_owned()])
    );
    Ok(())
}

#[test]
fn r1_10_the_page_loads_nothing_of_a_kind_the_policy_does_not_name() -> Outcome {
    let policy = served_policy()?;
    for directive in [
        "default-src",
        "frame-src",
        "media-src",
        "object-src",
        "manifest-src",
        "base-uri",
        "form-action",
        "frame-ancestors",
    ] {
        let allowed = match directive {
            "base-uri" | "form-action" | "frame-ancestors" => {
                policy.get(directive).cloned().unwrap_or_default()
            }
            _ => sources(&policy, directive)?,
        };
        assert_eq!(allowed, only("'none'"), "{directive}");
    }
    Ok(())
}

#[test]
fn r1_10_no_directive_names_a_remote_source() -> Outcome {
    let local = ["'self'", "'none'", "ipc:", "http://ipc.localhost"];
    for (directive, allowed) in served_policy()? {
        for source in allowed {
            assert!(
                local.contains(&source.as_str()),
                "{directive} allows {source}"
            );
        }
    }
    Ok(())
}
