//! One encode/decode entry point per format, generic over the serde types.

use serde::{de::DeserializeOwned, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Json,
    Ron,
    Toml,
    Postcard,
    MessagePack,
}

impl Format {
    pub const ALL: [Format; 5] = [
        Format::Json,
        Format::Ron,
        Format::Toml,
        Format::Postcard,
        Format::MessagePack,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Format::Json => "json",
            Format::Ron => "ron",
            Format::Toml => "toml",
            Format::Postcard => "postcard",
            Format::MessagePack => "msgpack",
        }
    }

    pub fn ext(self) -> &'static str {
        self.name()
    }

    pub fn is_text(self) -> bool {
        matches!(self, Format::Json | Format::Ron | Format::Toml)
    }
}

pub fn encode<T: Serialize>(fmt: Format, value: &T) -> Result<Vec<u8>, String> {
    match fmt {
        // serde_json pretty uses a fixed 2-space indent and struct field
        // order, which is the stable formatting ADR 0001 asks for.
        Format::Json => serde_json::to_string_pretty(value)
            .map(String::into_bytes)
            .map_err(|e| e.to_string()),
        Format::Ron => ron::ser::to_string_pretty(
            value,
            ron::ser::PrettyConfig::new().indentor("  "),
        )
        .map(String::into_bytes)
        .map_err(|e| e.to_string()),
        Format::Toml => toml::to_string_pretty(value)
            .map(String::into_bytes)
            .map_err(|e| e.to_string()),
        Format::Postcard => postcard::to_allocvec(value).map_err(|e| e.to_string()),
        Format::MessagePack => rmp_serde::to_vec_named(value).map_err(|e| e.to_string()),
    }
}

pub fn decode<T: DeserializeOwned>(fmt: Format, bytes: &[u8]) -> Result<T, String> {
    match fmt {
        Format::Json => serde_json::from_slice(bytes).map_err(|e| e.to_string()),
        Format::Ron => {
            let s = std::str::from_utf8(bytes).map_err(|e| e.to_string())?;
            ron::from_str(s).map_err(|e| e.to_string())
        }
        Format::Toml => {
            let s = std::str::from_utf8(bytes).map_err(|e| e.to_string())?;
            toml::from_str(s).map_err(|e| e.to_string())
        }
        Format::Postcard => postcard::from_bytes(bytes).map_err(|e| e.to_string()),
        Format::MessagePack => rmp_serde::from_slice(bytes).map_err(|e| e.to_string()),
    }
}
