//! The providers the candidate connects, the model that does each kind of work, and the test of a
//! provider (`coding-agent/specs/03-llm.md` section 5.6).

use findsyoujobs_store::llm::{self as rows, LastWord, Provider as ProviderRow, Route as RouteRow};
use findsyoujobs_store::ops::{self, State, Subject};
use findsyoujobs_store::{Connection, StoreError, holds, settings};
use reqwest::Url;
#[cfg(feature = "schema")]
use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::gate::pays_extra;
use super::ledger::try_once;
use super::prices::CHECKED;
use super::subscriptions::{installed, on_a_plan};
use super::tools::{INSTALL_PAGE, MOST_AT_ONCE, SIGN_IN};
use super::{Billing, Company, CostSource, Engine, Kind, Message, Provider, Request, Role};
use crate::app::NoInput;
use crate::dispatch::Ctx;
use crate::error::{CoreError, ErrorCode};
use crate::runner::kinds::OpCtx;
use crate::runner::{self, Operation, OperationInput};
use crate::secrets::Secret;
use crate::settings::known;
use crate::titles;

/// A key shows the end of itself only while at least this many of its characters stay hidden.
const HIDDEN: usize = 16;
const SHOWN: usize = 4;

/// A model that reasons spends tokens before its first word: 152 of them on 1 line of JSON, measured
/// on GLM-5.3 Flash. A lower limit would cut its reply and fail a key that works.
const TEST_TOKENS: u32 = 1024;

/// Every provider the app knows, in the order Settings lists them.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct Providers {
    pub providers: Vec<KnownProvider>,
    /// The day the app's price list was read, as YYYY-MM-DD.
    pub prices_checked: String,
}

#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct KnownProvider {
    pub provider: Provider,
    pub company: Company,
    /// Who pays for the next call, as far as the last one says. A plan that is used up can go on for money.
    pub billing: Billing,
    /// Whether the app gives it work. If not, the provider's own tool can't turn its tools off, so the app
    /// never starts it.
    pub is_supported: bool,
    /// The provider's own address. Null for a plan, and for a model on this computer.
    pub default_base_url: Option<String>,
    /// The page where the candidate makes a key, or null for a provider that takes none.
    pub keys_page: Option<String>,
    /// The command-line tool behind a plan that the app runs, or null.
    pub command: Option<Command>,
    /// Null until the candidate connects it.
    pub connection: Option<ConnectedProvider>,
}

/// How the candidate gets a command-line tool ready.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct Command {
    /// What they type in a terminal to sign in.
    pub sign_in: String,
    /// The maker's own page on how to install it.
    pub install_page: String,
    /// How many calls it runs at once, whatever "Calls at once" says.
    pub most_at_once: u8,
}

#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct ConnectedProvider {
    /// The address the app calls, or null for a plan.
    pub base_url: Option<String>,
    /// The candidate gave a key when they connected it.
    pub has_key: bool,
    /// The provider's public prefix, "…" and the key's last 4 characters, or null when that would
    /// leave too little of the key hidden.
    pub key_hint: Option<String>,
    /// Why its last result was bad, or null. `auth_failed` and `cli_started_on_key` come from any call, and any
    /// other code from a test. It stands until a call works.
    pub fault: Option<ErrorCode>,
    /// Null until this connection is tested.
    pub last_test: Option<LastTest>,
}

#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct LastTest {
    pub operation_id: String,
    pub state: State,
    pub error_code: Option<ErrorCode>,
    pub answer: Option<TestAnswer>,
}

/// What a test that worked found.
#[derive(Deserialize, Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct TestAnswer {
    /// The model that answered, by the provider's name for it.
    pub model: String,
    #[cfg_attr(feature = "schema", schemars(range(min = 0, max = MOST_MS)))]
    pub latency_ms: i64,
    /// In US dollars, or null when nobody knows.
    #[cfg_attr(feature = "schema", schemars(schema_with = "dollars"))]
    pub cost_usd: Option<f64>,
    pub cost_source: CostSource,
}

#[cfg(feature = "schema")]
const MOST_MS: i64 = (1 << 53) - 1;

/// The provider that an action is about.
#[derive(Deserialize, Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct ProviderInput {
    pub provider: Provider,
}

/// The input of `llm.providers.connect`. It has no `Debug`, because it holds the key.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct Connect {
    pub provider: Provider,
    /// Only a model on this computer works without one.
    pub key: Option<String>,
    /// The provider's own address when it is left out.
    pub base_url: Option<String>,
}

/// The models a provider offers.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct Models {
    pub models: Vec<String>,
    /// The day the app's own list was read, as YYYY-MM-DD, or null for the provider's live list.
    pub checked: Option<String>,
}

/// The provider and the model of each kind of work.
#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct Routes {
    pub routes: Vec<Route>,
    /// The app keeps a resume that no model was asked to read. The next model that gets the work `extract`
    /// reads it in 1 call, for the job titles it fits.
    pub resume_waits: bool,
}

#[derive(Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct Route {
    pub kind: Kind,
    /// Null when this work is off.
    pub provider: Option<Provider>,
    /// Null until the candidate picks one or a test finds one.
    pub model: Option<String>,
}

/// The input of `llm.routes.set`.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct SetRoute {
    pub kind: Kind,
    pub provider: Option<Provider>,
    pub model: Option<String>,
}

/// The input of `llm.routes.set_all`. With no model, each kind of work gets the provider's default for it.
#[derive(Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct SetAllRoutes {
    pub provider: Provider,
    pub model: Option<String>,
}

/// A connected provider, 1 of its models, and all that a call needs.
pub(super) struct Target {
    pub provider: Provider,
    pub engine: Engine,
    pub model: String,
    pub key: Option<Secret>,
    /// The candidate gave the address, so the app's price list says nothing about it.
    pub own_address: bool,
}

pub async fn providers(ctx: Ctx, _input: NoInput) -> Result<Providers, CoreError> {
    let read = ctx.store.read(|db| {
        let mut connected = Vec::new();
        for row in rows::providers(db)? {
            let test = match &row.test_id {
                Some(id) => match ops::get(db, id)? {
                    Some(operation) => Some((operation, ops::result(db, id)?)),
                    None => None,
                },
                None => None,
            };
            let last = rows::last_word(db, &row.provider)?;
            let pays_extra = pays_extra(db, &row.provider)?;
            connected.push((row, last, pays_extra, test));
        }
        Ok(connected)
    });
    let mut connected = Vec::new();
    for (row, last, pays_extra, test) in read.await? {
        let provider: Provider = known("provider", &row.provider)?;
        let preset = provider.preset();
        let shown = ConnectedProvider {
            base_url: row.base_url.or(preset.base_url.map(str::to_owned)),
            has_key: row.has_key,
            key_hint: row.key_hint,
            fault: fault(last.as_ref(), test.as_ref().map(|(test, _)| test))?,
            last_test: test.map(last_test).transpose()?,
        };
        connected.push((provider, pays_extra, shown));
    }
    let providers = Provider::ALL.map(|provider| {
        let place = connected.iter().position(|(known, ..)| *known == provider);
        let (pays_extra, connection) = match place.map(|place| connected.swap_remove(place)) {
            Some((_, pays_extra, shown)) => (pays_extra, Some(shown)),
            None => (false, None),
        };
        KnownProvider {
            provider,
            company: provider.company(),
            billing: Billing::of(provider, pays_extra),
            is_supported: provider.is_supported(),
            default_base_url: provider.preset().base_url.map(str::to_owned),
            keys_page: provider.preset().keys_page.map(str::to_owned),
            command: (provider == Provider::Claude).then(|| Command {
                sign_in: SIGN_IN.to_owned(),
                install_page: INSTALL_PAGE.to_owned(),
                most_at_once: MOST_AT_ONCE,
            }),
            connection,
        }
    });
    Ok(Providers {
        providers: providers.into(),
        prices_checked: CHECKED.to_owned(),
    })
}

/// While no provider has work, the connected one gets every kind of it.
///
/// The key goes to the keychain before the row is written. A crash in between leaves a key that the
/// next connect replaces. The row keeps the key's hint, so no screen reads the keychain to show it.
pub async fn connect(ctx: Ctx, input: Connect) -> Result<Providers, CoreError> {
    let provider = input.provider;
    provider.supported()?;
    let preset = provider.preset();
    let is_plan = provider == Provider::Claude;
    let base_url = match is_plan {
        true => None,
        false => given_address(input.base_url.as_deref(), preset.base_url)?,
    };
    let key = given_key(input.key.as_deref())?;
    if is_plan {
        if input.key.is_some() || input.base_url.is_some() {
            return Err(CoreError::new(
                ErrorCode::InvalidInput,
                "a plan takes no key and no address",
            ));
        }
        on_a_plan(&ctx.clock, &installed(&ctx).await?).await?;
    }
    let has_key = key.is_some();
    let key_hint = key
        .as_ref()
        .and_then(|key| hint(preset.key_prefix, key.expose()));
    match key {
        Some(key) => ctx.secrets.set(account(provider), key).await?,
        None if is_plan => {}
        None if provider == Provider::Local => ctx.secrets.delete(account(provider)).await?,
        None => return Err(key_missing(provider)),
    }
    let now_ms = ctx.clock.now();
    ctx.runner
        .moving(move |db| {
            let name = provider.name();
            let (base_url, key_hint) = (base_url.as_deref(), key_hint.as_deref());
            rows::connect(db, name, base_url, has_key, key_hint, now_ms)?;
            if rows::routes(db)?
                .iter()
                .all(|route| route.provider.is_none())
            {
                route_all(db, provider, None)?;
            }
            Ok(((), holds::clear_all(db, Some(name), now_ms)?))
        })
        .await?;
    titles::ask_once(&ctx).await?;
    providers(ctx, NoInput {}).await
}

/// The key goes first, so a failure never leaves a key behind that no screen shows.
pub async fn disconnect(ctx: Ctx, input: ProviderInput) -> Result<Providers, CoreError> {
    ctx.secrets.delete(account(input.provider)).await?;
    let now_ms = ctx.clock.now();
    ctx.runner
        .moving(move |db| {
            let name = input.provider.name();
            rows::disconnect(db, name)?;
            Ok(((), holds::clear_all(db, Some(name), now_ms)?))
        })
        .await?;
    providers(ctx, NoInput {}).await
}

pub async fn models(ctx: Ctx, input: ProviderInput) -> Result<Models, CoreError> {
    let provider = input.provider;
    provider.supported()?;
    let row = ctx
        .store
        .read(move |db| rows::provider(db, provider.name()))
        .await?;
    let own_address = row.as_ref().is_some_and(|row| row.base_url.is_some());
    if let (Some(listed), false) = (provider.preset().models, own_address) {
        return Ok(Models {
            models: listed.iter().map(|&model| model.to_owned()).collect(),
            checked: Some(CHECKED.to_owned()),
        });
    }
    let row = row.ok_or_else(|| not_connected(provider))?;
    Ok(Models {
        models: live_models(&ctx, provider, &row).await?,
        checked: None,
    })
}

pub async fn routes(ctx: Ctx, _input: NoInput) -> Result<Routes, CoreError> {
    let read = |db: &_| Ok((rows::routes(db)?, titles::resume_waits(db)?));
    let (routes, resume_waits) = ctx.store.read(read).await?;
    let routes = routes.into_iter().map(|row| {
        let provider = row.provider.as_deref();
        Ok(Route {
            kind: known("kind", &row.kind)?,
            provider: provider.map(|name| known("provider", name)).transpose()?,
            model: row.model,
        })
    });
    Ok(Routes {
        routes: routes.collect::<Result<_, CoreError>>()?,
        resume_waits,
    })
}

pub async fn set_route(ctx: Ctx, input: SetRoute) -> Result<Routes, CoreError> {
    let named = named_model(input.provider, input.model.as_deref())?;
    let route = route_to(input.provider, input.kind, named);
    move_work(ctx, input.provider, move |db| rows::set_route(db, &route)).await
}

pub async fn set_all_routes(ctx: Ctx, input: SetAllRoutes) -> Result<Routes, CoreError> {
    let provider = input.provider;
    let named = named_model(Some(provider), input.model.as_deref())?.map(str::to_owned);
    let set = move |db: &Connection| route_all(db, provider, named.as_deref());
    move_work(ctx, Some(provider), set).await
}

/// The tool of a plan gets the name as an argument, where one that starts with a dash is a flag.
fn named_model(provider: Option<Provider>, named: Option<&str>) -> Result<Option<&str>, CoreError> {
    let refused = |why: &str| Err(CoreError::new(ErrorCode::InvalidInput, why));
    match (provider, named.map(str::trim)) {
        (_, Some("")) | (None, Some(_)) => refused("a model needs a name and a provider"),
        (_, Some(flag)) if flag.starts_with('-') => refused("no model's name starts with a dash"),
        (_, named) => Ok(named),
    }
}

/// `kind` goes to the model that the candidate named, or to the provider's default one for it.
fn route_to(provider: Option<Provider>, kind: Kind, named: Option<&str>) -> RouteRow {
    let model = named.or_else(|| provider?.model_for(kind));
    RouteRow {
        kind: kind.name().to_owned(),
        provider: provider.map(|provider| provider.name().to_owned()),
        model: model.map(str::to_owned),
    }
}

/// How many jobs the app scores at once: as many as the candidate chose, and no more than a plan runs.
pub(crate) fn scores_at_once(db: &Connection) -> Result<usize, StoreError> {
    let chosen = settings::get(db)?.scoring_cap;
    let chosen = chosen.map_or(usize::MAX, usize::from);
    Ok(match scores_on_a_plan(db)? {
        true => chosen.min(MOST_AT_ONCE.into()),
        false => chosen,
    })
}

/// Whether the scores that the app starts by itself wait now, because the candidate waits for a call, or because
/// 1 more score would take the last free turn of the plan from their next call.
pub(crate) fn gives_way(db: &Connection, running: usize) -> Result<bool, StoreError> {
    let takes_the_last_turn = running + 1 >= MOST_AT_ONCE.into();
    Ok(takes_the_last_turn && scores_on_a_plan(db)? || rows::is_awaited(db)?)
}

fn scores_on_a_plan(db: &Connection) -> Result<bool, StoreError> {
    let scorer = rows::route(db, Kind::Score.name())?.provider;
    Ok(scorer.as_deref() == Some(Provider::Claude.name()))
}

fn route_all(db: &Connection, provider: Provider, named: Option<&str>) -> Result<(), StoreError> {
    for kind in Kind::ROUTED {
        rows::set_route(db, &route_to(Some(provider), kind, named))?;
    }
    Ok(())
}

/// Changes which provider does which work. A provider that is not connected gets none.
async fn move_work(
    ctx: Ctx,
    provider: Option<Provider>,
    set: impl FnOnce(&Connection) -> Result<(), StoreError> + Send + 'static,
) -> Result<Routes, CoreError> {
    provider.map_or(Ok(()), Provider::supported)?;
    let moved = ctx.runner.moving(move |db| {
        let connected = match provider {
            Some(provider) => rows::provider(db, provider.name())?.is_some(),
            None => true,
        };
        if !connected {
            return Ok((false, Vec::new()));
        }
        set(db)?;
        Ok((true, holds::free_all(db)?))
    });
    match (moved.await?, provider) {
        (false, Some(provider)) => Err(not_connected(provider)),
        _ => {
            titles::ask_once(&ctx).await?;
            routes(ctx, NoInput {}).await
        }
    }
}

/// Queues the test, and links it to the provider, so the test's end shows on the provider's row.
pub async fn test(ctx: Ctx, input: ProviderInput) -> Result<Operation, CoreError> {
    let provider = input.provider;
    provider.supported()?;
    let row = ctx
        .store
        .read(move |db| rows::provider(db, provider.name()))
        .await?;
    if row.is_none() {
        return Err(not_connected(provider));
    }
    let id = ctx
        .runner
        .submit(
            Kind::LlmTest.name(),
            &ctx.caller,
            Subject::default(),
            json!(input),
        )
        .await?;
    let test_id = id.clone();
    ctx.store
        .write(move |db| rows::set_test(db, provider.name(), &test_id))
        .await?;
    runner::get(ctx, OperationInput { id }).await
}

/// 1 call that asks for 1 word. It makes no second attempt, so a refused key shows at once. The model that
/// answers gets the work that the provider has and no model does, which a model on this computer starts with.
pub(crate) async fn run_test(run: OpCtx, input: ProviderInput) -> Result<TestAnswer, CoreError> {
    let provider = input.provider;
    let read = run.core.store.read(move |db| {
        let row = rows::provider(db, provider.name())?;
        Ok((row, rows::routes(db)?))
    });
    let (row, routes) = read.await?;
    let row = row.ok_or_else(|| not_connected(provider))?;
    let used = routes
        .into_iter()
        .filter(|route| route.provider.as_deref() == Some(provider.name()))
        .find_map(|route| route.model);
    let model = match used.or(provider.preset().default_model.map(str::to_owned)) {
        Some(model) => model,
        None => first_model(&run.core, provider, &row).await?,
    };
    let target = target(&run.core, provider, &row, model.clone()).await?;
    let request = Request {
        kind: Kind::LlmTest,
        system: "Reply with the single word OK.".to_owned(),
        messages: vec![Message {
            role: Role::User,
            text: "OK?".to_owned(),
        }],
        max_tokens: TEST_TOKENS,
    };
    let answer = try_once(&run, &target, &request).await?;
    let filled = run.core.runner.moving(move |db| {
        let filled = rows::fill_models(db, provider.name(), &model)?;
        let freed = match filled {
            true => holds::free_all(db)?,
            false => Vec::new(),
        };
        Ok((filled, freed))
    });
    if filled.await? {
        titles::ask_once(&run.core).await?;
    }
    Ok(TestAnswer {
        model: answer.reply.model,
        latency_ms: answer.latency_ms,
        cost_usd: answer.cost.usd,
        cost_source: answer.cost.source,
    })
}

/// The provider and the model that the candidate chose for `kind`. A plan whose tool started on a key gets no
/// more work until a test works or the candidate connects it again, because that key can pay for each try.
pub(super) async fn routed(ctx: &Ctx, kind: Kind) -> Result<Target, CoreError> {
    let read = ctx.store.read(move |db| {
        let route = rows::route(db, kind.name())?;
        let row = match &route.provider {
            Some(provider) => rows::provider(db, provider)?,
            None => None,
        };
        let last = match &row {
            Some(row) => rows::last_word(db, &row.provider)?,
            None => None,
        };
        Ok((row, route.model, last))
    });
    let (Some(row), Some(model), last) = read.await? else {
        return Err(CoreError::new(
            ErrorCode::NoModel,
            format!("no model does the work {}", kind.name()),
        ));
    };
    if fault(last.as_ref(), None)? == Some(ErrorCode::CliStartedOnKey) {
        let why = "the last call started on an API key, and no call worked since";
        return Err(CoreError::new(ErrorCode::CliStartedOnKey, why));
    }
    let provider = known("provider", &row.provider)?;
    target(ctx, provider, &row, model).await
}

async fn target(
    ctx: &Ctx,
    provider: Provider,
    row: &ProviderRow,
    model: String,
) -> Result<Target, CoreError> {
    provider.supported()?;
    let engine = match provider {
        Provider::Claude => Engine::Command(installed(ctx).await?),
        _ => Engine::Http(provider.at(address(provider, row)?)),
    };
    let key = stored_key(ctx, provider, row).await?;
    Ok(Target {
        provider,
        engine,
        model,
        key,
        own_address: row.base_url.is_some(),
    })
}

async fn stored_key(
    ctx: &Ctx,
    provider: Provider,
    row: &ProviderRow,
) -> Result<Option<Secret>, CoreError> {
    if !row.has_key {
        return Ok(None);
    }
    let key = ctx.secrets.get(account(provider)).await?;
    key.map(Some).ok_or_else(|| key_missing(provider))
}

/// At its own address only `OpenRouter` has a live list, and it gives that list without a key.
async fn live_models(
    ctx: &Ctx,
    provider: Provider,
    row: &ProviderRow,
) -> Result<Vec<String>, CoreError> {
    let at = provider.at(address(provider, row)?);
    let key = match &row.base_url {
        Some(_) => stored_key(ctx, provider, row).await?,
        None => None,
    };
    let key = key.as_ref().map(Secret::expose);
    let mut models = ctx.llm.models(provider, &at, key).await?;
    models.sort_unstable();
    models.dedup();
    Ok(models)
}

async fn first_model(
    ctx: &Ctx,
    provider: Provider,
    row: &ProviderRow,
) -> Result<String, CoreError> {
    let models = live_models(ctx, provider, row).await?;
    models.into_iter().next().ok_or_else(|| {
        let detail = format!("{} lists no model", provider.name());
        CoreError::new(ErrorCode::ModelUnavailable, detail)
    })
}

/// A refusal stands whatever a later test says, because only a call that works ends it. A plan that is used up
/// is no fault, because its hold says so for as long as it is true.
fn fault(
    last: Option<&(LastWord, i64)>,
    test: Option<&ops::Operation>,
) -> Result<Option<ErrorCode>, CoreError> {
    let code = match (last, test) {
        (Some((LastWord::Refused(code), _)), _) => Some(code.as_str()),
        (Some((_, ended_at)), Some(test)) if test.finished_at < Some(*ended_at) => None,
        (_, Some(test)) if test.state == State::Failed => test.error_code.as_deref(),
        _ => None,
    };
    let code = code.map(|code| known("error_code", code)).transpose()?;
    Ok(code.filter(|code| *code != ErrorCode::ExtraUsageOff))
}

fn last_test((row, result): (ops::Operation, Option<Value>)) -> Result<LastTest, CoreError> {
    let broken = |error: serde_json::Error| {
        let detail = format!("the result of test {}: {error}", row.id);
        CoreError::new(ErrorCode::StoreFailed, detail)
    };
    let error_code = row.error_code.as_deref();
    Ok(LastTest {
        state: row.state,
        error_code: error_code
            .map(|code| known("error_code", code))
            .transpose()?,
        answer: result
            .map(serde_json::from_value)
            .transpose()
            .map_err(broken)?,
        operation_id: row.id,
    })
}

/// The address the app calls.
fn address(provider: Provider, row: &ProviderRow) -> Result<Url, CoreError> {
    let text = row.base_url.as_deref().or(provider.preset().base_url);
    let text = text.ok_or_else(|| {
        let detail = format!("{} has no address", provider.name());
        CoreError::new(ErrorCode::StoreFailed, detail)
    })?;
    parsed(text)
}

/// The address to keep, or `None` for the provider's own.
fn given_address(given: Option<&str>, own: Option<&str>) -> Result<Option<String>, CoreError> {
    let given = given.unwrap_or_default().trim().trim_end_matches('/');
    if given.is_empty() && own.is_some() {
        return Ok(None);
    }
    let url = parsed(given)?;
    let url = url.as_str().trim_end_matches('/');
    Ok((Some(url) != own).then(|| url.to_owned()))
}

/// The detail leaves the address out, because a candidate can paste a key into the wrong field.
fn parsed(address: &str) -> Result<Url, CoreError> {
    let refused = |why: &str| CoreError::new(ErrorCode::AddressInvalid, why);
    let url = Url::parse(address).map_err(|error| refused(&error.to_string()))?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err(refused("the address starts with neither http nor https"));
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err(refused("the address holds a user name or a password"));
    }
    if url.query().is_some() || url.fragment().is_some() {
        return Err(refused("the address holds a ? or a #"));
    }
    Ok(url)
}

fn given_key(given: Option<&str>) -> Result<Option<Secret>, CoreError> {
    let key = given.unwrap_or_default().trim();
    if key.is_empty() {
        return Ok(None);
    }
    if !key.chars().all(|letter| letter.is_ascii_graphic()) {
        return Err(CoreError::new(
            ErrorCode::KeyInvalid,
            "the key holds a space or a character that no key has",
        ));
    }
    Ok(Some(Secret::new(key.to_owned())))
}

fn hint(prefix: Option<&str>, key: &str) -> Option<String> {
    let prefix = prefix.filter(|prefix| key.starts_with(prefix));
    let prefix = prefix.unwrap_or_default();
    let secret: Vec<char> = key.chars().skip(prefix.chars().count()).collect();
    let end = secret.len().checked_sub(SHOWN)?;
    (end >= HIDDEN).then(|| format!("{prefix}…{}", secret[end..].iter().collect::<String>()))
}

fn account(provider: Provider) -> String {
    format!("llm/{}", provider.name())
}

fn not_connected(provider: Provider) -> CoreError {
    let detail = format!("{} is not connected", provider.name());
    CoreError::new(ErrorCode::NoModel, detail)
}

fn key_missing(provider: Provider) -> CoreError {
    let detail = format!("the keychain holds no key for {}", provider.name());
    CoreError::new(ErrorCode::KeyMissing, detail)
}

#[cfg(feature = "schema")]
pub(crate) fn dollars(_: &mut SchemaGenerator) -> Schema {
    json_schema!({ "type": ["number", "null"] })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn r3_12_a_hint_shows_4_characters_only_when_16_stay_hidden() {
        let router = Provider::OpenRouter.preset().key_prefix;
        let anthropic = Provider::Anthropic.preset().key_prefix;
        let secret = "0123456789abcdefghij".repeat(5);
        for (prefix, key, shown) in [
            (None, &secret[..10], None),
            (None, &secret[..19], None),
            (None, &secret[..20], Some("…ghij")),
            (None, &secret[..49], Some("…5678")),
            (router, &format!("sk-or-v1-{}", &secret[..12]), None),
            (
                anthropic,
                &format!("sk-ant-api03-{}", &secret[..95]),
                Some("sk-ant-…bcde"),
            ),
            (anthropic, &secret[..20], Some("…ghij")),
        ] {
            assert_eq!(hint(prefix, key).as_deref(), shown, "{key}");
        }
    }
}
