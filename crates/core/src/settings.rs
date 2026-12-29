use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hotkey {
    pub modifiers: u8,
    pub key: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub language: u8,
    pub hotkeys: [Hotkey; 3],
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: 0,
            hotkeys: [0, 1, 2].map(|key| Hotkey { modifiers: 0, key }),
        }
    }
}

impl Settings {
    pub fn parse(text: &str) -> Self {
        serde_json::from_str::<Self>(text)
            .ok()
            .filter(|s| s.language < 2 && s.hotkeys.iter().all(|h| h.modifiers < 3 && h.key < 12))
            .unwrap_or_default()
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_and_rejects_invalid() {
        let mut settings = Settings::default();
        settings.language = 1;
        assert_eq!(Settings::parse(&settings.to_json()), settings);
        settings.hotkeys[0].key = 40;
        assert_eq!(Settings::parse(&settings.to_json()), Settings::default());
    }
}