//! Terminal-safe output formatting for discovery details (PRD §7 F2).

use crate::CompatibleLight;

/// Escapes control and non-printable characters so untrusted device names
/// cannot inject terminal control sequences.
#[must_use]
pub fn escape_terminal(value: &str) -> String {
    value.chars().flat_map(char::escape_default).collect()
}

/// Formats compatible lights for optional local `--details` output.
#[must_use]
pub fn format_details(devices: &[CompatibleLight]) -> Vec<String> {
    devices
        .iter()
        .map(|light| {
            let rssi = light
                .rssi
                .map_or_else(|| "unknown".to_owned(), |value| format!("{value} dBm"));
            let status = if light.is_tested() {
                "tested"
            } else {
                "untested"
            };
            format!(
                "name=\"{}\" address={} rssi={rssi} {status}",
                escape_terminal(&light.name),
                escape_terminal(&light.address.to_string()),
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use btleplug::api::{AddressType, BDAddr};

    use super::*;

    fn light(name: &str, address: [u8; 6], rssi: Option<i16>) -> CompatibleLight {
        CompatibleLight {
            name: name.to_owned(),
            address: BDAddr::from(address),
            address_type: Some(AddressType::Public),
            rssi,
        }
    }

    #[test]
    fn escapes_terminal_control_characters() {
        let escaped = escape_terminal("MELK-OF10\x1b[31m\n\t\"\\");
        assert_eq!(escaped, "MELK-OF10\\u{1b}[31m\\n\\t\\\"\\\\");
        assert!(!escaped.contains('\x1b'));
        assert!(!escaped.contains('\n'));
        assert!(!escaped.contains('\t'));
    }

    #[test]
    fn details_include_escaped_name_address_signal_and_status() {
        let devices = [
            light("MELK-OF10   4A2F\x1b[2J", [0xAA; 6], Some(-42)),
            light("MELK-OF21   9C01", [0xBB; 6], None),
        ];
        let lines = format_details(&devices);
        assert_eq!(
            lines,
            [
                r#"name="MELK-OF10   4A2F\u{1b}[2J" address=AA:AA:AA:AA:AA:AA rssi=-42 dBm tested"#,
                r#"name="MELK-OF21   9C01" address=BB:BB:BB:BB:BB:BB rssi=unknown untested"#,
            ]
        );
        assert!(lines.iter().all(|line| !line.contains('\x1b')));
    }
}
