//! What a call cost, and where the number comes from (`coding-agent/specs/03-llm.md` section 5.2).
//!
//! Each price was read on [`CHECKED`] from the provider's own page:
//! - Anthropic: <https://platform.claude.com/docs/en/about-claude/pricing>, with the price of a
//!   5-minute cache write
//! - OpenAI: <https://developers.openai.com/api/docs/pricing>, with the price of a 30-minute cache
//!   write
//! - Google: <https://ai.google.dev/gemini-api/docs/pricing>, read on 2026-12-26. From 2027-01-12 a
//!   cache write costs more than the input rate, so the price of a call that reports one is unknown
//! - xAI: <https://docs.x.ai/developers/pricing>, read on 2026-12-26
//! - Z.ai: <https://docs.z.ai/guides/overview/pricing>
//! - OpenCode: <https://opencode.ai/docs/zen/>

#[cfg(feature = "schema")]
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::{Provider, Reach, Request, Usage};

/// The day the prices and the model lists were read.
pub const CHECKED: &str = "2026-12-24";

/// Who says what a call cost.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum CostSource {
    /// The provider reported it.
    Provider,
    /// The app's price list.
    PriceList,
    /// A plan covers it, so it adds nothing to the spend.
    Plan,
    /// The plan was used up and the account pays for more, as the tool reports it.
    ExtraUsage,
    /// A model on this computer.
    Local,
    Unknown,
}

impl CostSource {
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Provider => "provider",
            Self::PriceList => "price_list",
            Self::Plan => "plan",
            Self::ExtraUsage => "extra_usage",
            Self::Local => "local",
            Self::Unknown => "unknown",
        }
    }

    /// Where the provider's costs come from, when it answers at the address the app knows.
    fn usual(provider: Provider) -> Self {
        match provider {
            Provider::OpenRouter | Provider::OpenCode => Self::Provider,
            Provider::Anthropic
            | Provider::OpenAi
            | Provider::Google
            | Provider::Xai
            | Provider::Zai => Self::PriceList,
            Provider::ZaiCoding
            | Provider::Claude
            | Provider::Codex
            | Provider::Agy
            | Provider::Grok => Self::Plan,
            Provider::Local => Self::Local,
        }
    }
}

/// How the candidate pays for the calls to a provider, whatever its address.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Billing {
    /// Each call adds to the spend.
    PerCall,
    /// A plan covers the calls.
    Plan,
    /// The model runs on this computer.
    Free,
}

impl Billing {
    /// `pays_extra` says that the provider's last call was one that its plan did not cover.
    pub(super) fn of(provider: Provider, pays_extra: bool) -> Self {
        match CostSource::usual(provider) {
            _ if pays_extra => Self::PerCall,
            CostSource::Provider
            | CostSource::PriceList
            | CostSource::ExtraUsage
            | CostSource::Unknown => Self::PerCall,
            CostSource::Plan => Self::Plan,
            CostSource::Local => Self::Free,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Cost {
    pub usd: Option<f64>,
    pub source: CostSource,
}

impl Cost {
    pub const UNKNOWN: Self = Self {
        usd: None,
        source: CostSource::Unknown,
    };

    fn nothing(source: CostSource) -> Self {
        Self {
            usd: Some(0.0),
            source,
        }
    }
}

/// The cost of a call that got as far as `reach`. It is never a guess: a call that broke off has a
/// known cost only when the provider reported one. Claude can go on for money once its plan is used up, so
/// its plan covers only a call that Claude ended.
pub(super) fn cost(
    provider: Provider,
    own_address: bool,
    model: &str,
    usage: &Usage,
    reach: Reach,
) -> Cost {
    if usage.pays_extra {
        return Cost {
            usd: usage.cost_usd,
            source: CostSource::ExtraUsage,
        };
    }
    let usual = CostSource::usual(provider);
    if usual == CostSource::Local || reach == Reach::Refused {
        return Cost::nothing(usual);
    }
    if let Some(usd) = usage.cost_usd {
        return Cost {
            usd: Some(usd),
            source: CostSource::Provider,
        };
    }
    if own_address {
        return Cost::UNKNOWN;
    }
    if usual == CostSource::Plan {
        return match (provider, reach) {
            (Provider::Claude, Reach::BrokeOff) => Cost::UNKNOWN,
            _ => Cost::nothing(usual),
        };
    }
    let listed = match reach {
        Reach::Whole => price_of(provider, model).and_then(|price| price.of(usage)),
        Reach::Refused | Reach::BrokeOff => None,
    };
    listed.map_or(Cost::UNKNOWN, |usd| Cost {
        usd: Some(usd),
        source: CostSource::PriceList,
    })
}

/// More tokens than a provider adds around the messages of a call.
const ENVELOPE: u32 = 64;

/// The most that a call can cost by the price list, if its prompt has `more` bytes than `request`: no token is shorter
/// than 1 byte. `None` when the list has no price for the model. OpenRouter takes the price of the model's maker.
pub(crate) fn at_most(provider: &str, model: &str, request: &Request, more: u32) -> Option<f64> {
    let routed = provider == Provider::OpenRouter.name();
    let of_maker = model.split_once('/').filter(|_| routed);
    let (maker, name) = of_maker.unwrap_or((provider, model));
    let maker = maker.replace("-ai", "ai");
    let maker = Provider::ALL.into_iter().find(|one| one.name() == maker)?;
    let price = price_of(maker, name).or_else(|| price_of(maker, &name.replace('.', "-")))?;
    let texts = request.messages.iter().map(|message| message.text.len());
    let prompt = u32::try_from(request.system.len() + texts.sum::<usize>()).ok()?;
    let prompt = prompt.checked_add(more)?.checked_add(ENVELOPE)?;
    let rates = price.rates_for(prompt.into());
    let input = rates.input.max(rates.cache_write.unwrap_or_default());
    Some((f64::from(prompt) * input + f64::from(request.max_tokens) * rates.output) / 1_000_000.0)
}

/// US dollars per million tokens.
#[derive(Clone, Copy)]
struct Rates {
    input: f64,
    output: f64,
    cache_read: f64,
    cache_write: Option<f64>,
}

struct Price {
    rates: Rates,
    /// The rates of a whole call whose prompt is longer than this many tokens.
    long: Option<(u64, Rates)>,
}

const fn rates(input: f64, output: f64, cache_read: f64, cache_write: f64) -> Rates {
    Rates {
        input,
        output,
        cache_read,
        cache_write: Some(cache_write),
    }
}

const fn no_write(input: f64, output: f64, cache_read: f64) -> Rates {
    Rates {
        input,
        output,
        cache_read,
        cache_write: None,
    }
}

fn price_of(provider: Provider, model: &str) -> Option<Price> {
    let (rates, long) = match (provider, model) {
        (Provider::Anthropic, "claude-haiku-5-5") => (
            rates(0.10, 0.50, 0.01, 0.125),
            Some((100_000, rates(0.50, 2.50, 0.05, 0.625))),
        ),
        (Provider::Anthropic, "claude-sonnet-5-6") => (rates(2.0, 10.0, 0.10, 2.50), None),
        (Provider::Anthropic, "claude-opus-5-6") => (rates(4.0, 20.0, 0.20, 5.0), None),
        (Provider::Anthropic, "claude-fable-5-2") => (rates(8.0, 40.0, 0.20, 10.0), None),
        (Provider::OpenAi, "gpt-6-luna") => (
            rates(0.10, 0.50, 0.01, 0.125),
            Some((272_000, rates(0.20, 0.75, 0.02, 0.25))),
        ),
        (Provider::OpenAi, "gpt-6.1-terra") => (
            rates(1.0, 5.0, 0.05, 1.25),
            Some((272_000, rates(2.0, 7.50, 0.10, 2.50))),
        ),
        (Provider::OpenAi, "gpt-6.2-sol") => (
            rates(2.0, 10.0, 0.10, 2.50),
            Some((272_000, rates(4.0, 15.0, 0.20, 5.0))),
        ),
        (Provider::OpenAi, "gpt-6.3-astra") => (
            rates(8.0, 40.0, 0.40, 10.0),
            Some((272_000, rates(16.0, 60.0, 0.80, 20.0))),
        ),
        (Provider::Google, "gemini-helium" | "gemini-4-hydrogen") => {
            (no_write(1.50, 7.50, 0.075), None)
        }
        (Provider::Google, "gemini-4-neon") => (no_write(3.0, 15.0, 0.15), None),
        (Provider::Google, "gemini-4-carbon") => (no_write(4.0, 20.0, 0.20), None),
        (Provider::Xai, "grok-4.3") => (
            no_write(1.25, 2.50, 0.20),
            Some((199_999, no_write(2.50, 5.0, 0.40))),
        ),
        (Provider::Xai, "grok-4.5") => (
            no_write(2.0, 6.0, 0.30),
            Some((199_999, no_write(4.0, 12.0, 0.60))),
        ),
        (Provider::Xai, "grok-4.6" | "grok-4.7") => (
            no_write(2.0, 6.0, 0.50),
            Some((199_999, no_write(4.0, 12.0, 1.0))),
        ),
        (Provider::Zai | Provider::OpenCode, "glm-5.3-flash") => (no_write(0.15, 0.50, 0.03), None),
        (Provider::Zai, "glm-5.3-flashx") => (no_write(0.37, 1.25, 0.075), None),
        (Provider::Zai, "glm-5.3" | "glm-5.4") => (no_write(1.4, 4.4, 0.26), None),
        (Provider::OpenCode, "qwen3.8-omni-flash") => (rates(0.113, 0.382, 0.014, 0.113), None),
        (Provider::OpenCode, "deepseek-v4-pro") => (no_write(1.74, 3.48, 0.145), None),
        (Provider::OpenCode, "qwen3.8-max") => (rates(2.0, 6.0, 0.25, 2.50), None),
        (Provider::OpenCode, "kimi-k3.1-pro") => (rates(2.0, 10.0, 0.20, 2.0), None),
        (Provider::OpenCode, "kimi-k3") => (rates(3.0, 15.0, 0.30, 3.0), None),
        _ => return None,
    };
    Some(Price { rates, long })
}

impl Price {
    fn rates_for(&self, tokens_in: u64) -> Rates {
        match self.long {
            Some((limit, long)) if tokens_in > limit => long,
            _ => self.rates,
        }
    }

    fn of(&self, usage: &Usage) -> Option<f64> {
        let (tokens_in, tokens_out) = (usage.tokens_in?, usage.tokens_out?);
        let read = usage.tokens_cache_read.unwrap_or(0);
        let written = usage.tokens_cache_write.unwrap_or(0);
        let rates = self.rates_for(tokens_in);
        let write_rate = match written {
            0 => 0.0,
            _ => rates.cache_write?,
        };
        let fresh = tokens_in.checked_sub(read)?.checked_sub(written)?;
        let millionths = tokens(fresh)? * rates.input
            + tokens(read)? * rates.cache_read
            + tokens(written)? * write_rate
            + tokens(tokens_out)? * rates.output;
        Some(millionths / 1_000_000.0)
    }
}

fn tokens(count: u64) -> Option<f64> {
    u32::try_from(count).ok().map(f64::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn used(tokens_in: u64, tokens_out: u64) -> Usage {
        Usage {
            tokens_in: Some(tokens_in),
            tokens_out: Some(tokens_out),
            ..Usage::default()
        }
    }

    #[test]
    fn r4_21_a_read_of_a_4_page_resume_costs_less_than_2_cents_by_each_default_model() {
        let read = used(3_000, 1_000);
        let costs = Provider::ALL.iter().filter_map(|&provider| {
            let model = provider.preset().default_model?;
            let is_listed = CostSource::usual(provider) == CostSource::PriceList;
            is_listed.then(|| cost(provider, false, model, &read, Reach::Whole).usd)
        });
        let costs: Vec<_> = costs.collect();
        assert_eq!(costs.len(), 5);
        assert!(
            costs.iter().all(|usd| usd.is_some_and(|usd| usd < 0.02)),
            "{costs:?}"
        );
    }

    /// The screen names these dollars before a press (`ui/src/settings/cost.ts`, and
    /// `coding-agent/specs/ui.md` section 4.2 for the tokens).
    #[test]
    fn each_likely_cost_on_screen_is_enough_for_every_listed_model() {
        let works = [
            ("score", used(5_000, 800), 0.08),
            ("tailor", used(6_000, 3_000), 0.17),
            ("apply", used(15_244, 1_417), 0.18),
            ("mail", used(1_000, 100), 0.02),
            ("draft", used(4_000, 300), 0.05),
        ];
        for provider in Provider::ALL {
            for model in provider.preset().models.unwrap_or_default() {
                for (work, tokens, at_most) in &works {
                    let usd = cost(provider, false, model, tokens, Reach::Whole).usd;
                    let is_enough = usd.is_some_and(|usd| usd < *at_most);
                    assert!(is_enough, "{work} by {provider:?} {model}: {usd:?}");
                }
            }
        }
    }

    fn haiku(usage: &Usage, reach: Reach) -> Cost {
        cost(Provider::Anthropic, false, "claude-haiku-5-5", usage, reach)
    }

    fn listed(usd: f64) -> Cost {
        Cost {
            usd: Some(usd),
            source: CostSource::PriceList,
        }
    }

    #[test]
    fn r3_11_every_model_the_app_lists_has_a_price_or_a_plan() {
        for provider in Provider::ALL {
            let preset = provider.preset();
            for model in preset.models.unwrap_or_default() {
                let priced = cost(provider, false, model, &used(1, 1), Reach::Whole);
                assert!(priced.usd.is_some(), "{provider:?} {model}");
            }
            if let (Some(default), Some(models)) = (preset.default_model, preset.models) {
                assert!(models.contains(&default), "{provider:?} {default}");
            }
        }
    }

    #[test]
    fn r3_6_a_long_prompt_is_priced_by_its_tier_from_the_first_token_past_it() {
        assert_eq!(haiku(&used(100_000, 0), Reach::Whole), listed(0.01));
        assert_eq!(haiku(&used(200_000, 0), Reach::Whole), listed(0.1));
        let past = haiku(&used(100_001, 0), Reach::Whole).usd;
        assert!(past.is_some_and(|usd| usd > 0.05), "{past:?}");
    }

    #[test]
    fn r3_6_cached_tokens_are_priced_apart_from_the_rest_of_the_prompt() {
        let usage = Usage {
            tokens_cache_read: Some(60_000),
            tokens_cache_write: Some(20_000),
            ..used(100_000, 1_000)
        };
        let usd = haiku(&usage, Reach::Whole).usd.unwrap_or_default();
        assert!((usd - 0.0056).abs() < 1e-12, "{usd}");
        let more_cached_than_sent = Usage {
            tokens_cache_read: Some(11),
            ..used(10, 0)
        };
        assert_eq!(haiku(&more_cached_than_sent, Reach::Whole), Cost::UNKNOWN);
    }

    #[test]
    fn r3_6_a_cost_nobody_reported_and_no_list_holds_is_unknown_and_never_0() {
        let usage = used(10, 10);
        assert_eq!(haiku(&usage, Reach::BrokeOff), Cost::UNKNOWN);
        assert_eq!(haiku(&Usage::default(), Reach::Whole), Cost::UNKNOWN);
        for (provider, own_address, model) in [
            (Provider::Anthropic, false, "claude-of-tomorrow"),
            (Provider::Anthropic, true, "claude-haiku-5-5"),
            (Provider::ZaiCoding, true, "glm-5.3"),
            (Provider::OpenRouter, false, "anthropic/claude-haiku-5.5"),
        ] {
            let cost = cost(provider, own_address, model, &usage, Reach::Whole);
            assert_eq!(cost, Cost::UNKNOWN, "{provider:?} {model}");
        }
    }

    #[test]
    fn r3_6_a_refused_call_a_plan_and_this_computer_cost_0() {
        let usage = used(10, 10);
        assert_eq!(
            haiku(&Usage::default(), Reach::Refused),
            Cost::nothing(CostSource::PriceList)
        );
        assert_eq!(
            cost(Provider::ZaiCoding, false, "glm-5.3", &usage, Reach::Whole),
            Cost::nothing(CostSource::Plan)
        );
        assert_eq!(
            cost(Provider::Local, true, "any", &usage, Reach::BrokeOff),
            Cost::nothing(CostSource::Local)
        );
    }
}
