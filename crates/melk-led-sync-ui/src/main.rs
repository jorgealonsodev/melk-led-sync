use melk_led_sync_ui::{Language, run};

fn main() -> eframe::Result {
    let locale = ["LC_ALL", "LC_MESSAGES", "LANG"]
        .into_iter()
        .find_map(|key| std::env::var(key).ok())
        .unwrap_or_default();
    run(Language::from_locale(&locale))
}
