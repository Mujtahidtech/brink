//! Which language Haffa speaks. The words themselves are in `ui/i18n`; nothing the app sends the
//! panel is a sentence, only names the panel has words for.

use serde::{Deserialize, Serialize};

/// The language setting: the Mac's own, or one picked in the panel.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(from = "String", into = "&'static str")]
pub enum Language {
    System,
    English,
    Arabic,
}

impl From<Language> for &'static str {
    fn from(l: Language) -> Self {
        match l {
            Language::System => "system",
            Language::English => "en",
            Language::Arabic => "ar",
        }
    }
}

impl From<String> for Language {
    /// A language this version doesn't have follows the Mac, so it can't reset other settings.
    fn from(s: String) -> Self {
        match s.as_str() {
            "en" => Language::English,
            "ar" => Language::Arabic,
            _ => Language::System,
        }
    }
}

impl Language {
    /// The language to show, "en" or "ar". `preferred` is the Mac's list, most wanted first
    /// ("ar-EG", "en-GB"): the first one Haffa has wins, as in other Mac apps.
    pub fn resolve(self, preferred: &[String]) -> &'static str {
        match self {
            Language::English => "en",
            Language::Arabic => "ar",
            Language::System => preferred
                .iter()
                .find_map(|tag| match tag.split(['-', '_']).next().unwrap_or("").to_ascii_lowercase().as_str() {
                    "en" => Some("en"),
                    "ar" => Some("ar"),
                    _ => None,
                })
                .unwrap_or("en"),
        }
    }

    /// The language to show on this Mac right now.
    pub fn current(self) -> &'static str {
        #[cfg(target_os = "macos")]
        let preferred = crate::mac::system::preferred_languages();
        #[cfg(not(target_os = "macos"))]
        let preferred = Vec::new();
        self.resolve(&preferred)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn system(tags: &[&str]) -> &'static str {
        Language::System.resolve(&tags.iter().map(|t| t.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn follows_the_macs_first_language_it_has() {
        assert_eq!(system(&["ar-EG", "en-GB"]), "ar");
        assert_eq!(system(&["en-GB", "ar"]), "en");
        assert_eq!(system(&["fr-FR", "ar_SA", "en"]), "ar");
        assert_eq!(system(&["AR"]), "ar");
    }

    #[test]
    fn english_when_it_has_none_of_them() {
        assert_eq!(system(&[]), "en");
        // "arn" and "enm" are other languages that only start the same way.
        assert_eq!(system(&["fr", "arn", "enm", ""]), "en");
    }

    #[test]
    fn a_picked_language_wins() {
        assert_eq!(Language::English.resolve(&["ar".into()]), "en");
        assert_eq!(Language::Arabic.resolve(&["en".into()]), "ar");
    }

    #[test]
    fn saved_by_name_and_unknown_ones_follow_the_mac() {
        for (l, saved) in [(Language::System, "\"system\""), (Language::English, "\"en\""), (Language::Arabic, "\"ar\"")] {
            assert_eq!(serde_json::to_string(&l).unwrap(), saved);
            assert_eq!(serde_json::from_str::<Language>(saved).unwrap(), l);
        }
        assert_eq!(serde_json::from_str::<Language>("\"tlh\"").unwrap(), Language::System);
    }
}
