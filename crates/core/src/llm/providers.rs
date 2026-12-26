//! The providers the app knows: how each one is reached, and which models it offers. Each list was
//! read on [`CHECKED`](super::prices::CHECKED) from the provider's own page, which `prices.rs` names.

use reqwest::Url;
#[cfg(feature = "schema")]
use schemars::JsonSchema;
use serde::de::IntoDeserializer;
use serde::de::value::Error as UnknownWord;
use serde::{Deserialize, Serialize};

use super::{Address, Format, Kind};

/// Who the candidate pays. A company can offer more than 1 way to pay.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum Company {
    Anthropic,
    OpenAi,
    Google,
    Xai,
    Zai,
    OpenRouter,
    OpenCode,
    /// Nobody: a model on this computer.
    Local,
}

/// A provider, whose rows of the error tables sort its replies.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub enum Provider {
    #[serde(rename = "anthropic")]
    Anthropic,
    #[serde(rename = "openai")]
    OpenAi,
    #[serde(rename = "google")]
    Google,
    #[serde(rename = "xai")]
    Xai,
    #[serde(rename = "zai-coding")]
    ZaiCoding,
    #[serde(rename = "zai")]
    Zai,
    #[serde(rename = "openrouter")]
    OpenRouter,
    #[serde(rename = "opencode")]
    OpenCode,
    /// A model on this computer.
    #[serde(rename = "local")]
    Local,
}

pub(super) struct Preset {
    /// `None` when only the candidate knows it.
    pub base_url: Option<&'static str>,
    /// The page where the candidate makes a key.
    pub keys_page: Option<&'static str>,
    pub key_prefix: Option<&'static str>,
    pub default_model: Option<&'static str>,
    /// `None` when the provider's own list is the only one.
    pub models: Option<&'static [&'static str]>,
    messages: bool,
}

impl Provider {
    /// In the order the screens list them: by company, and a company's plan before its key.
    pub(super) const ALL: [Self; 9] = [
        Self::Anthropic,
        Self::OpenAi,
        Self::Google,
        Self::Xai,
        Self::ZaiCoding,
        Self::Zai,
        Self::OpenRouter,
        Self::OpenCode,
        Self::Local,
    ];

    pub(super) fn name(self) -> &'static str {
        match self {
            Self::Anthropic => "anthropic",
            Self::OpenAi => "openai",
            Self::Google => "google",
            Self::Xai => "xai",
            Self::OpenRouter => "openrouter",
            Self::ZaiCoding => "zai-coding",
            Self::Zai => "zai",
            Self::OpenCode => "opencode",
            Self::Local => "local",
        }
    }

    pub(super) fn named(name: &str) -> Result<Self, UnknownWord> {
        Self::deserialize(name.into_deserializer())
    }

    pub(super) fn company(self) -> Company {
        match self {
            Self::Anthropic => Company::Anthropic,
            Self::OpenAi => Company::OpenAi,
            Self::Google => Company::Google,
            Self::Xai => Company::Xai,
            Self::OpenRouter => Company::OpenRouter,
            Self::ZaiCoding | Self::Zai => Company::Zai,
            Self::OpenCode => Company::OpenCode,
            Self::Local => Company::Local,
        }
    }

    pub(super) fn preset(self) -> Preset {
        let nothing = Preset {
            base_url: None,
            keys_page: None,
            key_prefix: None,
            default_model: None,
            models: None,
            messages: false,
        };
        match self {
            Self::Local => nothing,
            Self::Anthropic => Preset {
                base_url: Some("https://api.anthropic.com"),
                keys_page: Some("https://platform.claude.com/settings/keys"),
                key_prefix: Some("sk-ant-"),
                default_model: Some("claude-haiku-5-5"),
                models: Some(&[
                    "claude-haiku-5-5",
                    "claude-sonnet-5-6",
                    "claude-opus-5-6",
                    "claude-fable-5-2",
                ]),
                messages: true,
            },
            Self::OpenAi => Preset {
                base_url: Some("https://api.openai.com/v1"),
                keys_page: Some("https://platform.openai.com/api-keys"),
                key_prefix: Some("sk-"),
                default_model: Some("gpt-6-luna"),
                models: Some(&[
                    "gpt-6-luna",
                    "gpt-6.1-terra",
                    "gpt-6.2-sol",
                    "gpt-6.3-astra",
                ]),
                messages: false,
            },
            Self::Google => Preset {
                base_url: Some("https://generativelanguage.googleapis.com/v1beta/openai"),
                keys_page: Some("https://aistudio.google.com/apikey"),
                key_prefix: None,
                default_model: Some("gemini-helium"),
                models: Some(&[
                    "gemini-helium",
                    "gemini-4-hydrogen",
                    "gemini-4-neon",
                    "gemini-4-carbon",
                ]),
                messages: false,
            },
            Self::Xai => Preset {
                base_url: Some("https://api.x.ai/v1"),
                keys_page: Some("https://console.x.ai"),
                key_prefix: Some("xai-"),
                default_model: Some("grok-4.3"),
                models: Some(&["grok-4.3", "grok-4.5", "grok-4.6", "grok-4.7"]),
                messages: false,
            },
            Self::OpenRouter => Preset {
                base_url: Some("https://openrouter.ai/api/v1"),
                keys_page: Some("https://openrouter.ai/settings/keys"),
                key_prefix: Some("sk-or-v1-"),
                default_model: Some("anthropic/claude-haiku-5.5"),
                models: None,
                messages: false,
            },
            Self::ZaiCoding => Preset {
                base_url: Some("https://api.z.ai/api/anthropic"),
                keys_page: Some("https://z.ai/manage-apikey/apikey-list"),
                key_prefix: None,
                default_model: Some("glm-5.3-flash"),
                models: Some(&["glm-5.3-flash", "glm-5.3", "glm-5.4"]),
                messages: true,
            },
            Self::Zai => Preset {
                base_url: Some("https://api.z.ai/api/paas/v4"),
                keys_page: Some("https://z.ai/manage-apikey/apikey-list"),
                key_prefix: None,
                default_model: Some("glm-5.3-flash"),
                models: Some(&["glm-5.3-flash", "glm-5.3-flashx", "glm-5.3", "glm-5.4"]),
                messages: false,
            },
            Self::OpenCode => Preset {
                base_url: Some("https://opencode.ai/inference/openai/v1"),
                keys_page: Some("https://opencode.ai/auth"),
                key_prefix: Some("sk-"),
                default_model: Some("glm-5.3-flash"),
                models: Some(&[
                    "glm-5.3-flash",
                    "qwen3.8-omni-flash",
                    "deepseek-v4-pro",
                    "qwen3.8-max",
                    "kimi-k3.1-pro",
                    "kimi-k3",
                ]),
                messages: false,
            },
        }
    }

    /// The model that does `kind` until the candidate picks another. What an employer reads and what Casey
    /// does get a stronger one.
    pub(super) fn model_for(self, kind: Kind) -> Option<&'static str> {
        match (self, kind) {
            (Self::Anthropic, Kind::Tailor | Kind::Cover | Kind::Apply | Kind::Chat) => {
                Some("claude-sonnet-5-6")
            }
            _ => self.preset().default_model,
        }
    }

    pub(super) fn at(self, base_url: Url) -> Address {
        let format = match self.preset().messages {
            true => Format::Anthropic,
            false => Format::OpenAiChat,
        };
        Address { format, base_url }
    }
}
