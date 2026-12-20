//! Shared interface language selection, translation catalogs and picker.
//!
//! Each enabled language has one `locales/<code>.txt` file with stable named
//! keys. Adding a language means adding its complete catalog file and one entry
//! to `supported_languages!`; nothing else advertises it.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use eframe::egui::{self, Color32, Stroke};

const LOCALE_ENV_VARS: [&str; 3] = ["LC_ALL", "LC_MESSAGES", "LANG"];

macro_rules! supported_languages {
    ($( $variant:ident => {
        code: $code:literal,
        native: $native:literal,
        prefixes: &[$($prefix:literal),* $(,)?],
        catalog: $catalog:expr $(,)?
    } ),+ $(,)?) => {
        /// Interface language. Only enabled languages are listed in [`Language::ALL`].
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum Language {
            $( $variant ),+
        }

        impl Language {
            /// Languages enabled in the interface.
            pub const ALL: &'static [Self] = &[ $( Self::$variant ),+ ];

            /// Stable locale code used by catalog files and environment matching.
            pub const fn code(self) -> &'static str {
                match self {
                    $( Self::$variant => $code ),+
                }
            }

            /// Language name written in the language itself.
            pub const fn native_name(self) -> &'static str {
                match self {
                    $( Self::$variant => $native ),+
                }
            }

            fn locale_prefixes(self) -> &'static [&'static str] {
                match self {
                    $( Self::$variant => &[$($prefix),*] ),+
                }
            }

            fn catalog_source(self) -> &'static str {
                match self {
                    $( Self::$variant => $catalog ),+
                }
            }
        }
    };
}

supported_languages! {
    English => {
        code: "en",
        native: "English",
        prefixes: &["en"],
        catalog: include_str!("../locales/en.txt"),
    },
    Spanish => {
        code: "es",
        native: "Español",
        prefixes: &["es"],
        catalog: include_str!("../locales/es.txt"),
    },
    PortugueseBrazil => {
        code: "pt-BR",
        native: "Português (Brasil)",
        prefixes: &["pt-br", "pt"],
        catalog: include_str!("../locales/pt-BR.txt"),
    },
    French => {
        code: "fr",
        native: "Français",
        prefixes: &["fr"],
        catalog: include_str!("../locales/fr.txt"),
    },
    German => {
        code: "de",
        native: "Deutsch",
        prefixes: &["de"],
        catalog: include_str!("../locales/de.txt"),
    },
    Italian => {
        code: "it",
        native: "Italiano",
        prefixes: &["it"],
        catalog: include_str!("../locales/it.txt"),
    },
    Russian => {
        code: "ru",
        native: "Русский",
        prefixes: &["ru"],
        catalog: include_str!("../locales/ru.txt"),
    },
    ChineseSimplified => {
        code: "zh-Hans",
        native: "简体中文",
        prefixes: &["zh-hans", "zh-cn", "zh-sg"],
        catalog: include_str!("../locales/zh-Hans.txt"),
    },
    Japanese => {
        code: "ja",
        native: "日本語",
        prefixes: &["ja"],
        catalog: include_str!("../locales/ja.txt"),
    },
    Korean => {
        code: "ko",
        native: "한국어",
        prefixes: &["ko"],
        catalog: include_str!("../locales/ko.txt"),
    },
}

impl Language {
    /// Resolves a locale tag such as `es_ES.UTF-8` or `pt-BR` to an enabled language.
    ///
    /// Unknown or empty locales fall back to English.
    pub fn from_locale(locale: &str) -> Self {
        let normalized = normalize_locale(locale);
        if normalized.is_empty() {
            return Self::English;
        }
        let mut best: Option<(usize, Self)> = None;
        for &language in Self::ALL {
            for &prefix in language.locale_prefixes() {
                if locale_matches(&normalized, prefix) {
                    let len = prefix.len();
                    if best.is_none_or(|(best_len, _)| len > best_len) {
                        best = Some((len, language));
                    }
                }
            }
        }
        best.map_or(Self::English, |(_, language)| language)
    }

    /// Resolves the language from `LC_ALL`, `LC_MESSAGES` and `LANG`.
    ///
    /// Empty or whitespace-only variables fall through to the next one.
    pub fn from_env() -> Self {
        Self::from_env_lookup(|key| std::env::var(key).ok())
    }

    /// Testable form of [`Self::from_env`] with an injected variable lookup.
    pub fn from_env_lookup(mut lookup: impl FnMut(&str) -> Option<String>) -> Self {
        for key in LOCALE_ENV_VARS {
            let Some(value) = lookup(key) else {
                continue;
            };
            let value = value.trim();
            if !value.is_empty() {
                return Self::from_locale(value);
            }
        }
        Self::English
    }

    /// Switches to the next enabled language.
    pub fn toggle(self) -> Self {
        let all = Self::ALL;
        let index = all
            .iter()
            .position(|&language| language == self)
            .unwrap_or(0);
        all[(index + 1) % all.len()]
    }

    pub(crate) fn lookup(self, key: &str) -> Option<&'static str> {
        self.catalog().entries.get(key).copied()
    }

    fn catalog(self) -> &'static Catalog {
        static CATALOGS: OnceLock<Vec<Catalog>> = OnceLock::new();
        let catalogs = CATALOGS.get_or_init(|| {
            Self::ALL
                .iter()
                .map(|language| match Catalog::parse(language.catalog_source()) {
                    Ok(catalog) => catalog,
                    Err(error) => {
                        eprintln!(
                            "melk-led-sync: invalid {} catalog: {error}",
                            language.code()
                        );
                        Catalog::default()
                    }
                })
                .collect()
        });
        let index = Self::ALL
            .iter()
            .position(|&language| language == self)
            .unwrap_or(0);
        &catalogs[index]
    }
}

fn normalize_locale(locale: &str) -> String {
    let primary = locale.trim().split(['.', '@']).next().unwrap_or("");
    primary.replace('_', "-").to_ascii_lowercase()
}

fn locale_matches(normalized: &str, prefix: &str) -> bool {
    normalized == prefix
        || normalized
            .strip_prefix(prefix)
            .is_some_and(|rest| rest.starts_with('-'))
}

#[derive(Debug, Default)]
struct Catalog {
    entries: BTreeMap<&'static str, &'static str>,
}

impl Catalog {
    fn parse(source: &'static str) -> Result<Self, String> {
        let mut entries = BTreeMap::new();
        for (index, raw) in source.lines().enumerate() {
            let line_number = index + 1;
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                return Err(format!("line {line_number}: missing '='"));
            };
            let key = key.trim();
            let value = value.trim();
            if key.is_empty()
                || !key.bytes().all(|byte| {
                    byte.is_ascii_lowercase()
                        || byte.is_ascii_digit()
                        || matches!(byte, b'.' | b'_' | b'-')
                })
            {
                return Err(format!("line {line_number}: invalid key {key:?}"));
            }
            if value.is_empty() {
                return Err(format!("line {line_number}: empty value for {key:?}"));
            }
            if entries.insert(key, value).is_some() {
                return Err(format!("line {line_number}: duplicate key {key:?}"));
            }
        }
        Ok(Self { entries })
    }
}

/// Returns the catalog text for `key`, falling back to English and then the key itself.
pub(crate) fn translate(language: Language, key: &'static str) -> &'static str {
    language
        .lookup(key)
        .or_else(|| Language::English.lookup(key))
        .unwrap_or(key)
}

/// Formats a catalog template by replacing `{name}` placeholders from `args`.
pub(crate) fn format(language: Language, key: &'static str, args: &[(&str, &str)]) -> String {
    let template = translate(language, key);
    let mut output = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(start) = rest.find('{') {
        output.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        if let Some(end) = after.find('}') {
            let name = &after[..end];
            if let Some((_, value)) = args.iter().find(|(candidate, _)| *candidate == name) {
                output.push_str(value);
                rest = &after[end + 1..];
                continue;
            }
        }
        output.push('{');
        rest = after;
    }
    output.push_str(rest);
    output
}

/// Visual tokens shared by the live and demo language pickers.
pub(crate) struct LanguagePickerStyle {
    pub text: Color32,
    pub selected_text: Color32,
    pub focus: Color32,
    pub width: f32,
}

/// Renders the shared compact native-language selector; returns the newly chosen language.
pub(crate) fn language_picker(
    ui: &mut egui::Ui,
    current: Language,
    style: LanguagePickerStyle,
) -> Option<Language> {
    let mut selected = current;
    let combo = egui::ComboBox::from_id_salt("language_picker")
        .width(style.width)
        .height(420.0)
        .selected_text(
            egui::RichText::new(current.native_name())
                .strong()
                .color(style.selected_text),
        )
        .show_ui(ui, |ui| {
            for &language in Language::ALL {
                ui.selectable_value(
                    &mut selected,
                    language,
                    egui::RichText::new(language.native_name()).color(style.text),
                );
            }
        });
    if combo.response.has_focus() {
        ui.painter().rect_stroke(
            combo.response.rect.expand(2.0),
            9.0,
            Stroke::new(2.0, style.focus),
            egui::StrokeKind::Inside,
        );
    }
    (selected != current).then_some(selected)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_enabled_catalog_parses_and_shares_keys_and_placeholders() {
        let catalogs: Vec<(Language, Catalog)> = Language::ALL
            .iter()
            .map(|&language| {
                let catalog = Catalog::parse(language.catalog_source())
                    .unwrap_or_else(|error| panic!("{}: {error}", language.code()));
                (language, catalog)
            })
            .collect();
        let english = &catalogs
            .iter()
            .find(|(language, _)| *language == Language::English)
            .expect("English catalog")
            .1;
        for (language, catalog) in &catalogs {
            assert_eq!(
                catalog.entries.keys().collect::<Vec<_>>(),
                english.entries.keys().collect::<Vec<_>>(),
                "{} keys",
                language.code()
            );
            for (key, value) in &english.entries {
                let translated = catalog.entries.get(key).expect("shared key");
                assert_eq!(
                    placeholders(value),
                    placeholders(translated),
                    "{} placeholders for {key}",
                    language.code()
                );
            }
        }
    }

    #[test]
    fn every_public_text_enum_key_exists_in_every_enabled_catalog() {
        for &language in Language::ALL {
            let catalog = language.catalog();
            for key in crate::Tx::ALL {
                assert!(
                    catalog.entries.contains_key(key.key()),
                    "{} catalog missing Tx key {}",
                    language.code(),
                    key.key()
                );
            }
            for key in crate::live::LiveTx::ALL {
                assert!(
                    catalog.entries.contains_key(key.key()),
                    "{} catalog missing LiveTx key {}",
                    language.code(),
                    key.key()
                );
            }
        }
    }

    #[test]
    fn catalog_parser_rejects_malformed_keys_values_and_duplicates() {
        assert!(Catalog::parse("bad key = value").is_err());
        assert!(Catalog::parse("empty.value = ").is_err());
        assert!(Catalog::parse("no.equals").is_err());
        assert!(Catalog::parse("dup = one\ndup = two").is_err());
    }

    #[test]
    fn locale_prefixes_are_normalized_lowercase() {
        for &language in Language::ALL {
            for prefix in language.locale_prefixes() {
                assert_eq!(*prefix, prefix.to_ascii_lowercase());
                assert!(!prefix.contains('_'));
            }
        }
    }

    fn placeholders(value: &str) -> Vec<&str> {
        let mut found = Vec::new();
        let mut rest = value;
        while let Some(start) = rest.find('{') {
            let after = &rest[start + 1..];
            let Some(end) = after.find('}') else {
                break;
            };
            found.push(&after[..end]);
            rest = &after[end + 1..];
        }
        found.sort_unstable();
        found
    }
}
