use melk_led_sync_ui::{Language, run};

fn main() -> eframe::Result {
    run(Language::from_env())
}
