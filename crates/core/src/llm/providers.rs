//! The providers the app knows: how each one is reached, and which models it offers. Each list was
//! read on [`CHECKED`](super::prices::CHECKED) from the provider's own page, which `prices.rs` names.

use reqwest::Url;
#[cfg(feature = "schema")]
use schemars::JsonSchema;
use serde::de::IntoDeserializer;
use serde::de::value::Error as UnknownWord;
use serde::{Deserialize, Serialize};

use super::{Address, Format};

/// A provider, whose rows of the error tables sort its replies.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub enum Provider {
    #[serde(rename = "openrouter")]
    OpenRouter,
    #[serde(rename = "anthropic")]
    Anthropic,
    #[serde(rename = "openai")]
    OpenAi,
    #[serde(rename = "zai")]
    Zai,
    #[serde(rename = "zai-coding")]
    ZaiCoding,
    #[serde(rename = "opencode")]
    OpenCode,
    /// A model on this computer.
    #[serde(rename = "local")]
    Local,
}

pub(super) struct Preset {
    /// `None` when only the candidate knows it.
    pub base_url: Option<&'static str>,
    pub key_prefix: Option<&'static str>,
    pub default_model: Option<&'static str>,
    /// `None` when the provider's own list is the only one.
    pub models: Option<&'static [&'static str]>,
    messages: bool,
}

impl Provider {
    /// In the order Settings lists them.
    pub(super) const ALL: [Self; 7] = [
        Self::OpenRouter,
        Self::Anthropic,
        Self::OpenAi,
        Self::Zai,
        Self::ZaiCoding,
        Self::OpenCode,
        Self::Local,
    ];

    pub(super) fn name(self) -> &'static str {
        match self {
            Self::OpenRouter => "openrouter",
            Self::Anthropic => "anthropic",
            Self::OpenAi => "openai",
            Self::Zai => "zai",
            Self::ZaiCoding => "zai-coding",
            Self::OpenCode => "opencode",
            Self::Local => "local",
        }
    }

    pub(super) fn named(name: &str) -> Result<Self, UnknownWord> {
        Self::deserialize(name.into_deserializer())
    }

    pub(super) fn preset(self) -> Preset {
        match self {
            Self::OpenRouter => Preset {
                base_url: Some("https://openrouter.ai/api/v1"),
                key_prefix: Some("sk-or-v1-"),
                default_model: Some("anthropic/claude-haiku-5.5"),
                models: None,
                messages: false,
            },
            Self::Anthropic => Preset {
                base_url: Some("https://api.anthropic.com"),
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
            Self::Zai => Preset {
                base_url: Some("https://api.z.ai/api/paas/v4"),
                key_prefix: None,
                default_model: Some("glm-5.3-flash"),
                models: Some(&["glm-5.3-flash", "glm-5.3-flashx", "glm-5.3", "glm-5.4"]),
                messages: false,
            },
            Self::ZaiCoding => Preset {
                base_url: Some("https://api.z.ai/api/anthropic"),
                key_prefix: None,
                default_model: Some("glm-5.3-flash"),
                models: Some(&["glm-5.3-flash", "glm-5.3", "glm-5.4"]),
                messages: true,
            },
            Self::OpenCode => Preset {
                base_url: Some("https://opencode.ai/inference/openai/v1"),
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
            Self::Local => Preset {
                base_url: None,
                key_prefix: None,
                default_model: None,
                models: None,
                messages: false,
            },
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
