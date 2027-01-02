use fastrand::Rng;
use findsyoujobs_people::{
    Act, Arrival, Broke, Fault, FromModule, Meter, ModuleEnd, ToModule, Who,
};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::human;
use crate::router;

const PAGE: &str = include_str!("page.js").trim_ascii_end();
const TRIES: u32 = 3;

pub(crate) struct Link {
    end: ModuleEnd,
    pub(crate) rng: Rng,
    pub(crate) rest_ms: u64,
}

#[derive(Deserialize)]
struct Answered<T> {
    warning: Option<String>,
    shown: Option<T>,
}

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
    pub(crate) fn new(end: ModuleEnd) -> Self {
        let mut rng = Rng::new();
        Self {
            end,
            rest_ms: human::rest_between_sends(&mut rng),
            rng,
        }
    }

    pub(crate) async fn say(&self, message: FromModule) -> Result<(), Fault> {
        let said = self.end.to_app.send(message).await;
        said.map_err(|_| Fault::Cancelled)
    }

    async fn act(&mut self, act: Act) -> Result<Value, Fault> {
        self.say(FromModule::Browser(act)).await?;
        match self.end.from_app.recv().await {
            Some(ToModule::Browser(Ok(read))) => Ok(read),
            Some(ToModule::Browser(Err(broke))) => Err(self.why(broke).await),
            Some(ToModule::Cancel) | None => Err(Fault::Cancelled),
        }
    }

    async fn why(&mut self, broke: Broke) -> Fault {
        let is_target = matches!(broke, Broke::NoTarget { .. } | Broke::HeldBack { .. });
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
        match self.end.from_app.recv().await {
            Some(ToModule::Browser(Ok(read))) => wall(read).unwrap_or(fault),
            Some(ToModule::Browser(Err(_))) => fault,
            Some(ToModule::Cancel) | None => Fault::Cancelled,
        }
    }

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

    pub(crate) async fn read<T: DeserializeOwned>(
        &mut self,
        name: &str,
        arguments: &[&str],
    ) -> Result<Vec<T>, Fault> {
        let script = script(name, arguments);
        parsed(self.act(Act::Read { script }).await?)
    }

    pub(crate) async fn finds(&mut self, name: &str, arguments: &[&str]) -> Result<bool, Fault> {
        let found: Vec<Value> = self.read(name, arguments).await?;
        Ok(!found.is_empty())
    }

    pub(crate) async fn see<T: DeserializeOwned>(
        &mut self,
        name: &str,
        arguments: &[&str],
    ) -> Result<T, Fault> {
        self.see_from(Who::Page, name, arguments).await
    }

    pub(crate) async fn see_from<T: DeserializeOwned>(
        &mut self,
        who: Who,
        name: &str,
        arguments: &[&str],
    ) -> Result<T, Fault> {
        let script = script(name, arguments);
        parsed(self.act(Act::Await { script, who }).await?)
    }

    pub(crate) async fn wait_for(&mut self, name: &str) -> Result<(), Fault> {
        self.see::<Value>(name, &[]).await.map(drop)
    }

    pub(crate) async fn click(&mut self, name: &str, arguments: &[&str]) -> Result<(), Fault> {
        let act = Act::Click {
            find: script(name, arguments),
            path: human::path(&mut self.rng),
        };
        self.act(act).await.map(drop)
    }

    pub(crate) async fn type_in(
        &mut self,
        name: &str,
        arguments: &[&str],
        text: &str,
    ) -> Result<String, Fault> {
        let act = Act::Type {
            find: script(name, arguments),
            keys: human::typing(&mut self.rng, text),
        };
        parsed(self.act(act).await?)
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

    pub(crate) async fn unsent(&mut self) -> Result<(), Fault> {
        self.act(Act::Unsent).await.map(drop)
    }

    pub(crate) async fn send<T: DeserializeOwned>(
        &mut self,
        meters: Vec<Meter>,
        (name, arguments): (&str, &[&str]),
        (sign, of): (&str, &[&str]),
    ) -> Result<Option<T>, Fault> {
        let act = Act::Send {
            meters,
            find: script(name, arguments),
            path: human::path(&mut self.rng),
            rest_ms: self.rest_ms,
        };
        self.act(act).await?;
        let wanted = [&[sign, router::WARNINGS.as_str()], of].concat();
        let answered: Answered<T> = match self.see("answered", &wanted).await {
            Err(Fault::TimedOut { .. }) => Answered {
                warning: None,
                shown: None,
            },
            answered => answered?,
        };
        let mut warnings: Vec<_> = answered.warning.into_iter().collect();
        if warnings.is_empty() {
            self.look().await?;
            warnings = self.read("warnings", &[]).await?;
        }
        let Some(fault) = warnings.iter().find_map(|text| router::of_warning(text)) else {
            return Ok(answered.shown);
        };
        if matches!(fault, Fault::LimitReached { .. }) {
            self.unsent().await?;
        }
        Err(fault)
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
