//! Versioned message contract between the bundled Web UI and the native Windows host.
//!
//! The wire format is deliberately small and dependency-free:
//! `boostopia:v1:req|<id>|<command>|<url-encoded key=value pairs>`.
//! Legacy plain-string actions remain accepted during the migration.

use std::collections::BTreeMap;

pub const PREFIX: &str = "boostopia:v1:req|";
pub const MAX_MESSAGE_BYTES: usize = 8192;
pub const MAX_ID_BYTES: usize = 64;
pub const MAX_COMMAND_BYTES: usize = 96;
pub const MAX_QUERY_BYTES: usize = 4096;
pub const MAX_FIELDS: usize = 32;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    pub id: String,
    pub command: String,
    pub params: BTreeMap<String, String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Message {
    LegacyAction(String),
    Request(Request),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProtocolError {
    MessageTooLarge,
    UnsupportedProtocol,
    MalformedEnvelope,
    InvalidId,
    InvalidCommand,
    QueryTooLarge,
    TooManyParameters,
    InvalidParameter,
    DuplicateParameter,
    InvalidPercentEncoding,
    InvalidUtf8,
    ControlCharacter,
}

impl ProtocolError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::MessageTooLarge => "message_too_large",
            Self::UnsupportedProtocol => "unsupported_protocol",
            Self::MalformedEnvelope => "malformed_envelope",
            Self::InvalidId => "invalid_request_id",
            Self::InvalidCommand => "invalid_command",
            Self::QueryTooLarge => "query_too_large",
            Self::TooManyParameters => "too_many_parameters",
            Self::InvalidParameter => "invalid_parameter",
            Self::DuplicateParameter => "duplicate_parameter",
            Self::InvalidPercentEncoding => "invalid_percent_encoding",
            Self::InvalidUtf8 => "invalid_utf8",
            Self::ControlCharacter => "control_character",
        }
    }
}

/// Parses a WebView message. Unversioned messages are returned as legacy actions so
/// the existing HTML can be migrated incrementally without breaking the startup build.
pub fn parse_message(raw: &str) -> Result<Message, ProtocolError> {
    if raw.len() > MAX_MESSAGE_BYTES {
        return Err(ProtocolError::MessageTooLarge);
    }
    if !raw.starts_with("boostopia:") {
        return Ok(Message::LegacyAction(raw.to_string()));
    }
    if !raw.starts_with(PREFIX) {
        return Err(ProtocolError::UnsupportedProtocol);
    }

    let mut parts = raw.splitn(4, '|');
    let prefix = parts.next().ok_or(ProtocolError::MalformedEnvelope)?;
    let id = parts.next().ok_or(ProtocolError::MalformedEnvelope)?;
    let command = parts.next().ok_or(ProtocolError::MalformedEnvelope)?;
    let query = parts.next().ok_or(ProtocolError::MalformedEnvelope)?;
    if prefix != "boostopia:v1:req" {
        return Err(ProtocolError::UnsupportedProtocol);
    }
    if id.is_empty() || id.len() > MAX_ID_BYTES
        || !id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        return Err(ProtocolError::InvalidId);
    }
    if command.is_empty() || command.len() > MAX_COMMAND_BYTES
        || !command.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'.' || b == b'_' || b == b'-')
        || !command.as_bytes()[0].is_ascii_lowercase()
    {
        return Err(ProtocolError::InvalidCommand);
    }
    if query.len() > MAX_QUERY_BYTES {
        return Err(ProtocolError::QueryTooLarge);
    }

    let mut params = BTreeMap::new();
    if !query.is_empty() {
        for pair in query.split('&') {
            if pair.is_empty() { return Err(ProtocolError::InvalidParameter); }
            if params.len() >= MAX_FIELDS { return Err(ProtocolError::TooManyParameters); }
            let (key, value) = pair.split_once('=').ok_or(ProtocolError::InvalidParameter)?;
            let key = percent_decode(key)?;
            let value = percent_decode(value)?;
            if key.is_empty() || key.len() > 64
                || !key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
            {
                return Err(ProtocolError::InvalidParameter);
            }
            if value.chars().any(char::is_control) {
                return Err(ProtocolError::ControlCharacter);
            }
            if params.insert(key, value).is_some() {
                return Err(ProtocolError::DuplicateParameter);
            }
        }
    }

    Ok(Message::Request(Request {
        id: id.to_string(),
        command: command.to_string(),
        params,
    }))
}

fn percent_decode(input: &str) -> Result<String, ProtocolError> {
    let bytes = input.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() { return Err(ProtocolError::InvalidPercentEncoding); }
            let high = hex(bytes[i + 1]).ok_or(ProtocolError::InvalidPercentEncoding)?;
            let low = hex(bytes[i + 2]).ok_or(ProtocolError::InvalidPercentEncoding)?;
            decoded.push((high << 4) | low);
            i += 3;
        } else {
            decoded.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(decoded).map_err(|_| ProtocolError::InvalidUtf8)
}

fn hex(value: u8) -> Option<u8> {
    match value {
        b'0'..=b'9' => Some(value - b'0'),
        b'a'..=b'f' => Some(value - b'a' + 10),
        b'A'..=b'F' => Some(value - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_legacy_actions_during_migration() {
        assert_eq!(
            parse_message("get-games"),
            Ok(Message::LegacyAction("get-games".into()))
        );
    }

    #[test]
    fn parses_versioned_request_and_decodes_utf8_parameters() {
        let parsed = parse_message(
            "boostopia:v1:req|ui-17|games.search|query=NieR%3A%20Automata&source=steam",
        ).unwrap();
        assert_eq!(
            parsed,
            Message::Request(Request {
                id: "ui-17".into(),
                command: "games.search".into(),
                params: [
                    ("query".into(), "NieR: Automata".into()),
                    ("source".into(), "steam".into()),
                ].into_iter().collect(),
            })
        );
    }

    #[test]
    fn rejects_unknown_protocol_versions_and_malformed_envelopes() {
        assert_eq!(
            parse_message("boostopia:v2:req|id|games.scan|"),
            Err(ProtocolError::UnsupportedProtocol)
        );
        assert_eq!(
            parse_message("boostopia:v1:req|id|games.scan"),
            Err(ProtocolError::MalformedEnvelope)
        );
    }

    #[test]
    fn rejects_invalid_ids_commands_and_duplicate_parameters() {
        assert_eq!(
            parse_message("boostopia:v1:req|bad id|games.scan|"),
            Err(ProtocolError::InvalidId)
        );
        assert_eq!(
            parse_message("boostopia:v1:req|id|Games.Scan|"),
            Err(ProtocolError::InvalidCommand)
        );
        assert_eq!(
            parse_message("boostopia:v1:req|id|games.scan|id=one&id=two"),
            Err(ProtocolError::DuplicateParameter)
        );
    }

    #[test]
    fn rejects_bad_percent_encoding_invalid_utf8_and_control_characters() {
        assert_eq!(
            parse_message("boostopia:v1:req|id|games.search|query=%Q0"),
            Err(ProtocolError::InvalidPercentEncoding)
        );
        assert_eq!(
            parse_message("boostopia:v1:req|id|games.search|query=%FF"),
            Err(ProtocolError::InvalidUtf8)
        );
        assert_eq!(
            parse_message("boostopia:v1:req|id|games.search|query=%0A"),
            Err(ProtocolError::ControlCharacter)
        );
    }

    #[test]
    fn enforces_message_query_and_field_limits() {
        assert_eq!(
            parse_message(&format!("boostopia:v1:req|id|games.scan|{}", "x".repeat(MAX_QUERY_BYTES + 1))),
            Err(ProtocolError::QueryTooLarge)
        );
        let many = (0..=MAX_FIELDS).map(|i| format!("k{}=v", i)).collect::<Vec<_>>().join("&");
        assert_eq!(
            parse_message(&format!("boostopia:v1:req|id|games.scan|{}", many)),
            Err(ProtocolError::TooManyParameters)
        );
    }
}
