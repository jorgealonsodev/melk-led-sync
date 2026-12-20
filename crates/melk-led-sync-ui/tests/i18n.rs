use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use melk_led_sync_ui::Language;

fn locale_file_path(code: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("locales")
        .join(format!("{code}.txt"))
}

fn parse_catalog(source: &str) -> BTreeMap<String, String> {
    let mut entries = BTreeMap::new();
    for (index, raw) in source.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (key, value) = line
            .split_once('=')
            .unwrap_or_else(|| panic!("line {} is not key = value: {raw:?}", index + 1));
        let key = key.trim();
        let value = value.trim();
        assert!(
            !key.is_empty()
                && key.bytes().all(|byte| byte.is_ascii_lowercase()
                    || byte.is_ascii_digit()
                    || matches!(byte, b'.' | b'_' | b'-')),
            "line {} has an invalid stable key: {key:?}",
            index + 1
        );
        assert!(!value.is_empty(), "line {} has an empty value", index + 1);
        assert!(
            entries.insert(key.to_owned(), value.to_owned()).is_none(),
            "duplicate key {key:?}"
        );
    }
    entries
}

fn placeholders(value: &str) -> BTreeSet<&str> {
    let mut found = BTreeSet::new();
    let mut rest = value;
    while let Some(start) = rest.find('{') {
        let after = &rest[start + 1..];
        let Some(end) = after.find('}') else {
            break;
        };
        found.insert(&after[..end]);
        rest = &after[end + 1..];
    }
    found
}

fn from_pairs(pairs: &'static [(&'static str, &'static str)]) -> Language {
    Language::from_env_lookup(|key| {
        pairs
            .iter()
            .find(|(name, _)| *name == key)
            .map(|(_, value)| (*value).to_owned())
    })
}

#[test]
fn language_metadata_lists_only_enabled_native_languages() {
    let expected = [
        ("en", "English"),
        ("es", "Español"),
        ("pt-BR", "Português (Brasil)"),
        ("fr", "Français"),
        ("de", "Deutsch"),
        ("it", "Italiano"),
        ("ru", "Русский"),
        ("zh-Hans", "简体中文"),
        ("ja", "日本語"),
        ("ko", "한국어"),
    ];
    let actual: Vec<(&str, &str)> = Language::ALL
        .iter()
        .map(|language| (language.code(), language.native_name()))
        .collect();
    assert_eq!(actual, expected);
}

#[test]
fn locale_tags_and_regional_variants_map_to_supported_languages() {
    let expected = [
        ("en_US.UTF-8", "en"),
        ("en_GB", "en"),
        ("es_ES.UTF-8", "es"),
        ("es-419", "es"),
        ("pt_BR.UTF-8", "pt-BR"),
        ("pt-BR", "pt-BR"),
        ("pt_BR@euro", "pt-BR"),
        ("fr_FR.UTF-8", "fr"),
        ("fr_CA.UTF-8", "fr"),
        ("de_DE.UTF-8", "de"),
        ("de_AT.UTF-8", "de"),
        ("it_IT.UTF-8", "it"),
        ("ru_RU.UTF-8", "ru"),
        ("ru_RU.KOI8-R", "ru"),
        ("zh_CN.UTF-8", "zh-Hans"),
        ("zh-Hans", "zh-Hans"),
        ("zh_SG.UTF-8", "zh-Hans"),
        ("ja_JP.UTF-8", "ja"),
        ("ko_KR.UTF-8", "ko"),
    ];
    for (locale, code) in expected {
        assert_eq!(
            Language::from_locale(locale).code(),
            code,
            "locale {locale}"
        );
    }
    assert_eq!(Language::from_locale("zz_ZZ.UTF-8").code(), "en");
    assert_eq!(Language::from_locale("zh_TW.UTF-8").code(), "en");
}

#[test]
fn toggle_cycles_through_all_supported_languages_in_order() {
    let mut language = Language::English;
    let mut seen = Vec::new();
    for _ in 0..Language::ALL.len() {
        seen.push(language.code());
        language = language.toggle();
    }
    assert_eq!(language, Language::English);
    assert_eq!(
        seen,
        [
            "en", "es", "pt-BR", "fr", "de", "it", "ru", "zh-Hans", "ja", "ko"
        ]
    );
}

#[test]
fn locale_environment_falls_through_empty_values_in_order() {
    assert_eq!(
        from_pairs(&[
            ("LC_ALL", ""),
            ("LC_MESSAGES", "es_ES.UTF-8"),
            ("LANG", "en_US")
        ]),
        Language::Spanish
    );
    assert_eq!(
        from_pairs(&[("LC_ALL", "   "), ("LANG", "es_ES.UTF-8")]),
        Language::Spanish
    );
    assert_eq!(
        from_pairs(&[("LC_ALL", ""), ("LC_MESSAGES", ""), ("LANG", "es_AR.UTF-8")]),
        Language::Spanish
    );
    assert_eq!(
        from_pairs(&[("LC_ALL", ""), ("LC_MESSAGES", ""), ("LANG", "ru_RU.UTF-8")]).code(),
        "ru"
    );
    assert_eq!(
        from_pairs(&[("LC_ALL", ""), ("LC_MESSAGES", ""), ("LANG", "pt_BR.UTF-8")]).code(),
        "pt-BR"
    );
    assert_eq!(
        from_pairs(&[("LC_ALL", ""), ("LC_MESSAGES", ""), ("LANG", "zh_CN.UTF-8")]).code(),
        "zh-Hans"
    );
    assert_eq!(
        from_pairs(&[("LC_ALL", "en_US.UTF-8"), ("LANG", "es_ES.UTF-8")]),
        Language::English
    );
    assert_eq!(from_pairs(&[]), Language::English);
    assert_eq!(
        from_pairs(&[("LC_ALL", ""), ("LC_MESSAGES", "  ")]),
        Language::English
    );
}

#[test]
fn every_enabled_language_has_one_complete_catalog_file() {
    assert_eq!(
        Language::ALL.len(),
        10,
        "all ten S1 languages must be active"
    );
    let mut catalogs: Vec<(Language, BTreeMap<String, String>)> = Vec::new();
    for &language in Language::ALL {
        let path = locale_file_path(language.code());
        let source = std::fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("missing catalog {}: {error}", path.display()));
        let entries = parse_catalog(&source);
        assert!(
            entries.len() >= 100,
            "catalog {} unexpectedly small: {} entries",
            path.display(),
            entries.len()
        );
        catalogs.push((language, entries));
    }

    let english = &catalogs
        .iter()
        .find(|(language, _)| *language == Language::English)
        .expect("English catalog")
        .1;
    for (language, entries) in &catalogs {
        let english_keys: BTreeSet<&String> = english.keys().collect();
        let keys: BTreeSet<&String> = entries.keys().collect();
        assert_eq!(
            keys,
            english_keys,
            "{} catalog keys differ from English",
            language.code()
        );
        for (key, value) in english {
            let translated = entries.get(key).expect("same keys");
            assert_eq!(
                placeholders(value),
                placeholders(translated),
                "placeholder mismatch for {key:?} in {}",
                language.code()
            );
        }
        if language.code() != "en" {
            assert_ne!(
                entries.get("common.on"),
                english.get("common.on"),
                "{} must translate common.on, not copy English",
                language.code()
            );
            assert_ne!(
                entries.get("live.effect_warning"),
                english.get("live.effect_warning"),
                "{} must localize the flash warning",
                language.code()
            );
        }
    }
}

#[test]
fn catalogs_cover_dynamic_templates_units_warnings_errors_and_shortcuts() {
    let english = parse_catalog(
        &std::fs::read_to_string(locale_file_path("en")).expect("English catalog file"),
    );
    let required = [
        "app.name",
        "common.unit_percent",
        "common.unit_milliseconds",
        "common.middle_dot",
        "common.indexed_title",
        "demo.window_title",
        "demo.status_power",
        "demo.status_selected",
        "demo.mode_fixed",
        "demo.mode_effect",
        "demo.mode_ambilight",
        "demo.disabled_ambilight_hint",
        "demo.brightness_value",
        "demo.flash_warning",
        "demo.shortcuts_hint",
        "live.scan_done",
        "live.scan_error",
        "live.action_rejected",
        "live.action_uncertain",
        "live.action_not_sent",
        "live.no_lights_message",
        "live.no_supported_message",
        "live.selection_identity",
        "live.status_pair",
        "live.field_value",
        "live.signal_value",
        "live.signal_unknown",
        "live.unit_dbm",
        "live.selection_header",
        "live.power_button",
        "live.label_colon",
        "live.confirm_details",
        "live.mode_fixed",
        "live.mode_effect",
        "live.mode_ambilight",
        "live.ambilight",
        "live.error_missing_runtime_dir",
        "live.error_worker_stopped",
        "live.effect_warning",
        "live.keyboard_hint",
    ];
    for key in required {
        assert!(
            english.contains_key(key),
            "catalog missing stable key {key:?}"
        );
    }
}
