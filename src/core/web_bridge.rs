//! Request-envelope parser shared by the native host and platform-independent tests.
//!
//! Legacy plain-string actions remain supported during the bridge migration.
pub const REQUEST_PREFIX: &str = "__boostopia_request__:";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WebRequest<'a> {
    pub request_id: &'a str,
    pub action: &'a str,
}

/// Parse a request envelope. Returns Ok(None) for a legacy, unwrapped action.
pub fn parse_request(message: &str) -> Result<Option<WebRequest<'_>>, &'static str> {
    let Some(payload) = message.strip_prefix(REQUEST_PREFIX) else {
        return Ok(None);
    };
    let (request_id, action) = payload.split_once(':').ok_or("missing action separator")?;
    if request_id.is_empty()
        || request_id.len() > 64
        || !request_id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return Err("invalid request id");
    }
    if action.is_empty() {
        return Err("empty action");
    }
    if action.len() > 1024 {
        return Err("action exceeds 1024 bytes");
    }
    if action.chars().any(char::is_control) {
        return Err("action contains a control character");
    }
    Ok(Some(WebRequest { request_id, action }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_actions_remain_supported() {
        assert_eq!(parse_request("launch:0123456789abcdef").unwrap(), None);
    }

    #[test]
    fn parses_request_id_and_preserves_colons_in_action() {
        let request = parse_request("__boostopia_request__:m8-2:game-flag:0123456789abcdef:4")
            .unwrap()
            .unwrap();
        assert_eq!(request.request_id, "m8-2");
        assert_eq!(request.action, "game-flag:0123456789abcdef:4");
    }

    #[test]
    fn rejects_missing_separator() {
        assert_eq!(
            parse_request("__boostopia_request__:m8-2").unwrap_err(),
            "missing action separator"
        );
    }

    #[test]
    fn rejects_invalid_request_id() {
        assert_eq!(
            parse_request("__boostopia_request__:bad/id:boost").unwrap_err(),
            "invalid request id"
        );
    }

    #[test]
    fn rejects_empty_or_oversized_actions() {
        assert_eq!(
            parse_request("__boostopia_request__:m8-2:").unwrap_err(),
            "empty action"
        );
        let long = format!("__boostopia_request__:m8-2:{}", "x".repeat(1025));
        assert_eq!(parse_request(&long).unwrap_err(), "action exceeds 1024 bytes");
    }

    #[test]
    fn rejects_control_characters_in_actions() {
        assert_eq!(
            parse_request("__boostopia_request__:m8-2:boost\n").unwrap_err(),
            "action contains a control character"
        );
    }
}
