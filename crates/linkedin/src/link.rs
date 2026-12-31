use fastrand::Rng;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use tokio::sync::mpsc;

use crate::human;
use crate::message::{Act, Arrival, Broke, Fault, FromModule, ToModule};
use crate::pacing::Meter;
use crate::router;

const PAGE: &str = include_str!("page.js").trim_ascii_end();
const APPEARS_MS: u64 = 20_000;
const TRIES: u32 = 3;

/// The app's end of 1 request.
pub struct Line {
    pub from_module: mpsc::Receiver<FromModule>,
    pub to_module: mpsc::Sender<ToModule>,
}

/// The module's end of 1 request.
pub struct Link {
    out: mpsc::Sender<FromModule>,
    heard: mpsc::Receiver<ToModule>,
    pub(crate) rng: Rng,
}

/// The 2 ends that 1 request runs over.
pub fn line() -> (Line, Link) {
    let (out, from_module) = mpsc::channel(1);
    let (to_module, heard) = mpsc::channel(1);
    let line = Line {
        from_module,
        to_module,
    };
    let link = Link {
        out,
        heard,
        rng: Rng::new(),
    };
    (line, link)
}

/// A call of a function of `page.js`.
fn script(name: &str, arguments: &[&str]) -> String {
    let arguments: Vec<_> = arguments
        .iter()
        .map(|text| json!(text).to_string())
        .collect();
    format!(
        "(verbs) => ({PAGE})(verbs).{name}({})",
        arguments.join(", ")
    )
}

impl Link {
    pub(crate) async fn say(&self, message: FromModule) -> Result<(), Fault> {
        let said = self.out.send(message).await;
        said.map_err(|_| Fault::Cancelled)
    }

    async fn act(&mut self, act: Act) -> Result<Value, Fault> {
        self.say(FromModule::Browser(act)).await?;
        match self.heard.recv().await {
            Some(ToModule::Browser(Ok(read))) => Ok(read),
            Some(ToModule::Browser(Err(broke))) => Err(self.why(broke).await),
            Some(ToModule::Cancel) | None => Err(Fault::Cancelled),
        }
    }

    /// A control can be gone because the page became a wall.
    async fn why(&mut self, broke: Broke) -> Fault {
        let is_target = matches!(broke, Broke::NoTarget { .. });
        let fault = router::of_broke(broke);
        if !is_target {
            return fault;
        }
        let look = FromModule::Browser(Act::Read {
            script: script("warnings", &[]),
        });
        if self.say(look).await.is_err() {
            return Fault::Cancelled;
        }
        match self.heard.recv().await {
            Some(ToModule::Browser(Ok(read))) => wall(read).unwrap_or(fault),
            Some(ToModule::Browser(Err(_))) => fault,
            Some(ToModule::Cancel) | None => Fault::Cancelled,
        }
    }

    /// Loads a page of the site, and ends with the fault when the site shows another one.
    pub(crate) async fn open(&mut self, url: &str) -> Result<(), Fault> {
        let mut tried = 1;
        let arrival = loop {
            match self
                .act(Act::Open {
                    url: url.to_owned(),
                })
                .await
            {
                Err(Fault::Transient { .. }) if tried < TRIES => {
                    self.rest(2_000 * u64::from(tried)).await?;
                    tried += 1;
                }
                ended => break ended?,
            }
        };
        let Arrival { url, .. } = parsed(arrival)?;
        if let Some(fault) = router::of_address(&url) {
            return Err(fault);
        }
        self.wait_for("drawn").await?;
        let shown = self.act(Act::Read {
            script: script("warnings", &[]),
        });
        match wall(shown.await?) {
            Some(fault) => Err(fault),
            None => Ok(()),
        }
    }

    /// Everything that a function of `page.js` finds in the page now.
    pub(crate) async fn read<T: DeserializeOwned>(
        &mut self,
        name: &str,
        arguments: &[&str],
    ) -> Result<Vec<T>, Fault> {
        let script = script(name, arguments);
        parsed(self.act(Act::Read { script }).await?)
    }

    /// The same, as soon as the function gives something, or `None` when it never does.
    pub(crate) async fn see<T: DeserializeOwned>(
        &mut self,
        name: &str,
        arguments: &[&str],
    ) -> Result<Option<T>, Fault> {
        self.see_within(name, arguments, APPEARS_MS).await
    }

    pub(crate) async fn see_within<T: DeserializeOwned>(
        &mut self,
        name: &str,
        arguments: &[&str],
        within_ms: u64,
    ) -> Result<Option<T>, Fault> {
        let script = script(name, arguments);
        parsed(self.act(Act::Await { script, within_ms }).await?)
    }

    /// Ends once a function of `page.js` gives something, and fails when it never does.
    pub(crate) async fn wait_for(&mut self, name: &str) -> Result<(), Fault> {
        match self.see::<Value>(name, &[]).await? {
            Some(_) => Ok(()),
            None => Err(changed(name)),
        }
    }

    pub(crate) async fn click(&mut self, name: &str, arguments: &[&str]) -> Result<(), Fault> {
        let act = Act::Click {
            find: script(name, arguments),
            path: human::path(&mut self.rng),
        };
        self.act(act).await.map(drop)
    }

    pub(crate) async fn type_in(&mut self, name: &str, text: &str) -> Result<(), Fault> {
        let act = Act::Type {
            find: script(name, &[]),
            keys: human::typing(&mut self.rng, text),
        };
        self.act(act).await.map(drop)
    }

    pub(crate) async fn scroll(&mut self, down: u32) -> Result<(), Fault> {
        let turns = human::wheel(&mut self.rng, down);
        self.act(Act::Wheel { turns }).await.map(drop)
    }

    pub(crate) async fn look(&mut self) -> Result<(), Fault> {
        let ms = human::look(&mut self.rng);
        self.rest(ms).await
    }

    async fn rest(&mut self, ms: u64) -> Result<(), Fault> {
        self.act(Act::Rest { ms }).await.map(drop)
    }

    pub(crate) async fn spend(&mut self, meter: Meter) -> Result<(), Fault> {
        self.act(Act::Spend { meter }).await.map(drop)
    }

    /// The point of no return. After it, only a read can tell whether something went out.
    pub(crate) async fn commit(&mut self, meters: Vec<Meter>) -> Result<(), Fault> {
        self.act(Act::Commit { meters }).await.map(drop)
    }
}

pub(crate) fn changed(wanted: &str) -> Fault {
    Fault::PageChanged {
        wanted: wanted.to_owned(),
    }
}

fn wall(warnings: Value) -> Option<Fault> {
    let warnings: Vec<String> = serde_json::from_value(warnings).ok()?;
    warnings.iter().find_map(|text| router::of_warning(text))
}

fn parsed<T: DeserializeOwned>(read: Value) -> Result<T, Fault> {
    serde_json::from_value(read).map_err(|error| changed(&error.to_string()))
}
