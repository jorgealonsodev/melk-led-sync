use std::fs;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use melk_led_sync_engine::{
    AddressKind, Backend, BackendError, EngineError, ScannedLight, WantedState, serve,
};
use melk_led_sync_ipc::{Client, Mode, Request, Response, State};
use melk_led_sync_ui::Language;
use melk_led_sync_ui::live::{CLIENT_TIMEOUT, LiveApp, LiveError, LiveTx, live_text};

static NEXT: AtomicUsize = AtomicUsize::new(0);
const A: &str = "AA:AA:AA:AA:AA:01";
const B: &str = "BB:BB:BB:BB:BB:02";
const C: &str = "CC:CC:CC:CC:CC:03";

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!("mls-live-{}-{n}", std::process::id()));
        fs::DirBuilder::new()
            .mode(0o700)
            .create(&root)
            .expect("scratch root");
        Self(root)
    }

    fn root(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[derive(Default)]
struct FakeShared {
    scans: Vec<ScannedLight>,
    applied: Vec<(String, WantedState)>,
    scan_calls: usize,
    calls: usize,
    fail_next: bool,
}

struct FakeBackend(Arc<Mutex<FakeShared>>);

impl Backend for FakeBackend {
    fn scan(&mut self, _timeout: Duration) -> Result<Vec<ScannedLight>, BackendError> {
        let mut shared = self.0.lock().expect("lock");
        shared.scan_calls += 1;
        Ok(shared.scans.clone())
    }

    fn apply(&mut self, target: &ScannedLight, wanted: WantedState) -> Result<(), BackendError> {
        let mut shared = self.0.lock().expect("lock");
        shared.calls += 1;
        if shared.fail_next {
            shared.fail_next = false;
            return Err(BackendError::Uncertain);
        }
        shared.applied.push((target.address.clone(), wanted));
        Ok(())
    }
}

fn light(address: &str, name: &str, tested: bool, rssi: Option<i16>) -> ScannedLight {
    ScannedLight {
        name: name.into(),
        address: address.into(),
        address_type: Some(AddressKind::Public),
        rssi,
        tested,
    }
}

struct Harness {
    _scratch: Scratch,
    root: PathBuf,
    shared: Arc<Mutex<FakeShared>>,
    serving: JoinHandle<Result<(), EngineError>>,
}

fn start(scans: Vec<ScannedLight>) -> Harness {
    let scratch = Scratch::new();
    let root = scratch.root().to_path_buf();
    let shared = Arc::new(Mutex::new(FakeShared {
        scans,
        ..FakeShared::default()
    }));
    let backend = FakeBackend(Arc::clone(&shared));
    let serve_root = root.clone();
    let serving = thread::spawn(move || serve(&serve_root, backend));
    let client = Client::connect_with(
        &root,
        Duration::from_secs(2),
        Duration::from_secs(2),
        || Ok(()),
    )
    .expect("connect to fake engine");
    drop(client);
    Harness {
        _scratch: scratch,
        root,
        shared,
        serving,
    }
}

impl Harness {
    fn finish(self) {
        let Harness {
            _scratch,
            root,
            shared: _,
            serving,
        } = self;
        let mut client = Client::connect_with(
            &root,
            Duration::from_secs(2),
            Duration::from_secs(2),
            || Ok(()),
        )
        .expect("connect for quit");
        assert_eq!(
            client.request(&Request::Quit).expect("quit"),
            Response::Accepted
        );
        serving.join().expect("serve thread").expect("serve");
    }
}

fn wait_idle(app: &mut LiveApp) {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        app.poll();
        if !app.is_busy() {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for live worker; feedback: {}",
            app.feedback_text()
        );
        thread::sleep(Duration::from_millis(5));
    }
}

fn scanned_and_selected(harness: &Harness) -> LiveApp {
    let mut app = LiveApp::with_runtime_root(Language::English, harness.root.clone());
    wait_idle(&mut app);
    app.scan();
    wait_idle(&mut app);
    assert!(app.select(0), "first supported light should be selectable");
    assert_eq!(app.selected_address(), Some(A));
    app
}

fn apply_count(harness: &Harness) -> usize {
    harness.shared.lock().expect("lock").applied.len()
}

fn last_applied(harness: &Harness) -> Option<(String, WantedState)> {
    harness.shared.lock().expect("lock").applied.last().cloned()
}

fn backend_calls(harness: &Harness) -> usize {
    harness.shared.lock().expect("lock").calls
}

#[test]
fn fresh_client_timeout_covers_scan_and_ble_apply() {
    assert!(CLIENT_TIMEOUT >= Duration::from_secs(25));
}

#[test]
fn explicit_scan_lists_signal_name_address_untested_and_only_supported_selectable() {
    let harness = start(vec![
        light(A, "MELK-OF10", true, Some(-40)),
        light(B, "MELK-OF21", false, Some(-55)),
        light(C, "MELK-OF10", true, Some(-60)),
        light(C, "MELK-OF10", true, Some(-60)),
    ]);
    let mut app = LiveApp::with_runtime_root(Language::English, harness.root.clone());
    wait_idle(&mut app);
    assert_eq!(
        harness.shared.lock().expect("lock").scan_calls,
        0,
        "startup must not scan automatically"
    );
    assert_eq!(backend_calls(&harness), 0);

    app.scan();
    wait_idle(&mut app);
    let lights = app.lights();
    assert_eq!(lights.len(), 4);
    assert_eq!(
        (
            lights[0].name.as_str(),
            lights[0].address.as_str(),
            lights[0].rssi,
            lights[0].tested,
            lights[0].selectable
        ),
        ("MELK-OF10", A, Some(-40), true, true)
    );
    assert_eq!(
        (
            lights[1].name.as_str(),
            lights[1].address.as_str(),
            lights[1].rssi,
            lights[1].tested,
            lights[1].selectable
        ),
        ("MELK-OF21", B, Some(-55), false, false)
    );
    assert!(!lights[2].selectable, "ambiguous duplicate address");
    assert!(!lights[3].selectable, "ambiguous duplicate address");

    assert!(!app.select(1), "untested model must not be selectable");
    assert!(!app.select(2), "duplicate address must not be selectable");
    assert_eq!(app.selected_address(), None);
    assert!(app.select(0));
    assert_eq!(app.selected_address(), Some(A));
    assert_eq!(backend_calls(&harness), 0, "selection never writes");
    assert_eq!(apply_count(&harness), 0);

    app.set_color_rgb([255, 128, 0]);
    app.set_brightness(40);
    app.set_effect_values(61, 70, 80);
    assert_eq!(backend_calls(&harness), 0, "editing controls never writes");
    harness.finish();
}

#[test]
fn explicit_color_brightness_and_all_effect_confirmations() {
    let harness = start(vec![
        light(A, "MELK-OF10", true, Some(-40)),
        light(B, "MELK-OF21", false, Some(-55)),
    ]);
    let mut app = scanned_and_selected(&harness);
    assert_eq!(backend_calls(&harness), 0);

    app.set_color_rgb([255, 128, 0]);
    app.apply_color();
    wait_idle(&mut app);
    assert_eq!(
        last_applied(&harness),
        Some((A.into(), WantedState::Color(255, 128, 0)))
    );
    assert_eq!(
        app.lights()[0]
            .state
            .as_ref()
            .and_then(|state| state.mode.clone()),
        Some(Mode::Fixed("#ff8000".into(), 100))
    );
    assert_eq!(backend_calls(&harness), 1);

    app.set_brightness(40);
    app.apply_brightness();
    wait_idle(&mut app);
    assert_eq!(
        last_applied(&harness),
        Some((A.into(), WantedState::Color(102, 51, 0)))
    );
    assert_eq!(
        app.lights()[0]
            .state
            .as_ref()
            .and_then(|state| state.mode.clone()),
        Some(Mode::Fixed("#ff8000".into(), 40))
    );
    assert_eq!(backend_calls(&harness), 2);

    for (effect, speed, brightness) in [(61, 70, 80), (1, 10, 20)] {
        app.set_effect_values(effect, speed, brightness);
        let before = backend_calls(&harness);
        app.apply_effect();
        assert!(app.pending_effect().is_some(), "effect warning must ask");
        assert_eq!(
            backend_calls(&harness),
            before,
            "requesting an effect must not write before confirmation"
        );
        app.confirm_effect();
        wait_idle(&mut app);
        assert_eq!(
            last_applied(&harness),
            Some((A.into(), WantedState::Effect(effect, brightness, speed)))
        );
        assert_eq!(
            app.lights()[0]
                .state
                .as_ref()
                .and_then(|state| state.mode.clone()),
            Some(Mode::Effect(effect, speed, brightness))
        );
    }
    assert_eq!(backend_calls(&harness), 4);

    // Every effect, even one that does not flash, can be cancelled without a write.
    app.set_effect_values(2, 30, 40);
    let before = backend_calls(&harness);
    app.apply_effect();
    app.cancel_effect();
    assert!(app.pending_effect().is_none());
    assert_eq!(backend_calls(&harness), before);

    // Out-of-range values are rejected before any request is sent.
    app.set_effect_values(0, 30, 40);
    app.apply_effect();
    assert!(app.pending_effect().is_none());
    assert_eq!(backend_calls(&harness), before);

    // A mode change while off is remembered and reported as saved for power-on,
    // never as a physical success.
    app.set_power(false);
    wait_idle(&mut app);
    let before_apply = apply_count(&harness);
    app.set_color_rgb([1, 2, 3]);
    app.apply_color();
    wait_idle(&mut app);
    assert_eq!(
        apply_count(&harness),
        before_apply,
        "off link writes nothing"
    );
    let feedback = app.feedback_text().to_ascii_lowercase();
    assert!(feedback.contains("saved"), "feedback: {feedback}");
    assert!(
        !feedback.contains("sent to the light"),
        "feedback: {feedback}"
    );
    harness.finish();
}

#[test]
fn power_on_after_off_without_remembered_mode_applies_visible_fixed_color_once() {
    let harness = start(vec![light(A, "MELK-OF10", true, Some(-40))]);
    let mut app = scanned_and_selected(&harness);
    app.set_color_rgb([10, 20, 30]);
    app.set_brightness(40);

    app.set_power(false);
    wait_idle(&mut app);
    assert_eq!(last_applied(&harness), Some((A.into(), WantedState::Off)));
    let off = app.lights()[0].state.as_ref().expect("state");
    assert!(!off.enabled);
    assert_eq!(off.mode, None, "off without a remembered mode");

    let before = apply_count(&harness);
    app.set_power(true);
    wait_idle(&mut app);
    assert_eq!(
        apply_count(&harness),
        before + 1,
        "power-on should issue only the final visible mode write, no full-brightness flash"
    );
    assert_eq!(
        last_applied(&harness),
        Some((A.into(), WantedState::Color(4, 8, 12)))
    );
    let on = app.lights()[0].state.as_ref().expect("state");
    assert!(on.enabled);
    assert_eq!(on.mode, Some(Mode::Fixed("#0a141e".into(), 40)));
    harness.finish();
}

#[test]
fn uncertain_write_is_not_retried_and_is_not_reported_as_success() {
    let harness = start(vec![light(A, "MELK-OF10", true, Some(-40))]);
    let mut app = scanned_and_selected(&harness);
    app.set_color_rgb([255, 0, 0]);
    harness.shared.lock().expect("lock").fail_next = true;
    app.apply_color();
    wait_idle(&mut app);
    {
        let shared = harness.shared.lock().expect("lock");
        assert_eq!(shared.calls, 1, "no automatic write retry");
        assert!(shared.applied.is_empty());
    }
    let feedback = app.feedback_text().to_ascii_lowercase();
    assert!(feedback.contains("not"), "feedback: {feedback}");
    assert!(
        !feedback.contains("sent to the light"),
        "feedback: {feedback}"
    );
    assert!(!feedback.contains("light is on"), "feedback: {feedback}");
    let state = app.lights()[0].state.as_ref().expect("state");
    assert!(!state.connected);
    assert_eq!(state.mode, None);

    // An explicit user retry is allowed and is the second write attempt.
    app.apply_color();
    wait_idle(&mut app);
    assert_eq!(backend_calls(&harness), 2);
    assert_eq!(
        last_applied(&harness),
        Some((A.into(), WantedState::Color(255, 0, 0)))
    );
    harness.finish();
}

#[test]
fn rescan_clears_stale_selection_and_pending_confirmation() {
    let harness = start(vec![light(A, "MELK-OF10", true, Some(-40))]);
    let mut app = scanned_and_selected(&harness);
    app.set_effect_values(50, 50, 50);
    app.apply_effect();
    assert!(app.pending_effect().is_some());

    harness.shared.lock().expect("lock").scans = vec![light(B, "MELK-OF10", true, Some(-41))];
    app.scan();
    wait_idle(&mut app);
    assert_eq!(app.selected_address(), None, "stale target cleared");
    assert!(app.pending_effect().is_none(), "stale confirmation cleared");
    assert_eq!(backend_calls(&harness), 0);
    app.confirm_effect();
    assert_eq!(
        backend_calls(&harness),
        0,
        "cleared confirmation cannot write"
    );

    assert!(app.select(0));
    assert_eq!(app.selected_address(), Some(B));
    app.apply_color();
    wait_idle(&mut app);
    assert_eq!(
        last_applied(&harness),
        Some((B.into(), WantedState::Color(255, 255, 255)))
    );
    harness.finish();
}

#[test]
fn no_lights_and_missing_runtime_are_actionable_and_bilingual() {
    let harness = start(vec![]);
    let mut app = LiveApp::with_runtime_root(Language::English, harness.root.clone());
    wait_idle(&mut app);
    app.scan();
    wait_idle(&mut app);
    let english = app.empty_state_message().expect("empty state message");
    assert!(english.contains("No lights found"), "{english}");
    assert!(english.contains("Check power"), "{english}");
    assert!(english.contains("close the phone app"), "{english}");
    assert!(english.contains("Search again"), "{english}");

    app.set_language(Language::Spanish);
    let spanish = app.empty_state_message().expect("empty state message");
    assert!(spanish.contains("No se encontraron luces"), "{spanish}");
    assert!(spanish.contains("Buscar de nuevo"), "{spanish}");

    assert_eq!(
        live_text(Language::English, LiveTx::ThisLightShows),
        "This light shows"
    );
    assert_eq!(
        live_text(Language::Spanish, LiveTx::ThisLightShows),
        "Esta luz muestra"
    );
    assert_eq!(
        live_text(Language::English, LiveTx::FixedColor),
        "Fixed color"
    );
    assert_eq!(
        live_text(Language::Spanish, LiveTx::FixedColor),
        "Color fijo"
    );
    assert_eq!(
        live_text(Language::English, LiveTx::LightEffects),
        "Light effects"
    );
    assert_eq!(
        live_text(Language::Spanish, LiveTx::LightEffects),
        "Efectos de la luz"
    );
    assert_eq!(
        live_text(Language::English, LiveTx::Reconnecting),
        "Reconnecting…"
    );
    assert_eq!(
        live_text(Language::Spanish, LiveTx::Reconnecting),
        "Reconectando…"
    );
    harness.finish();

    let mut missing = LiveApp::with_runtime_error(Language::English, LiveError::MissingRuntimeDir);
    wait_idle(&mut missing);
    assert!(missing.feedback_text().contains("XDG_RUNTIME_DIR"));
}

fn key_input(key: eframe::egui::Key, modifiers: eframe::egui::Modifiers) -> eframe::egui::RawInput {
    eframe::egui::RawInput {
        events: vec![
            eframe::egui::Event::Key {
                key,
                physical_key: Some(key),
                pressed: true,
                repeat: false,
                modifiers,
            },
            eframe::egui::Event::Key {
                key,
                physical_key: Some(key),
                pressed: false,
                repeat: false,
                modifiers,
            },
        ],
        ..Default::default()
    }
}

fn render_once(ctx: &eframe::egui::Context, app: &mut LiveApp) {
    ctx.run_ui(eframe::egui::RawInput::default(), |ui| app.render(ui))
        .drop_without_applying_deltas();
}

fn wait_idle_rendering(ctx: &eframe::egui::Context, app: &mut LiveApp) {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        app.poll();
        render_once(ctx, app);
        if !app.is_busy() {
            return;
        }
        assert!(Instant::now() < deadline, "timed out rendering live app");
        thread::sleep(Duration::from_millis(5));
    }
}

fn press(ctx: &eframe::egui::Context, app: &mut LiveApp, key: eframe::egui::Key) {
    ctx.run_ui(key_input(key, eframe::egui::Modifiers::NONE), |ui| {
        app.render(ui);
    })
    .drop_without_applying_deltas();
    wait_idle_rendering(ctx, app);
}

#[test]
fn keyboard_shortcuts_drive_scan_selection_explicit_actions_confirm_and_language() {
    use eframe::egui::Key;

    let harness = start(vec![light(A, "MELK-OF10", true, Some(-40))]);
    let ctx = eframe::egui::Context::default();
    let mut app = LiveApp::with_runtime_root(Language::English, harness.root.clone());
    wait_idle(&mut app);
    render_once(&ctx, &mut app);
    let output = ctx.run_ui(eframe::egui::RawInput::default(), |ui| app.render(ui));
    assert!(!output.shapes.is_empty());
    output.drop_without_applying_deltas();

    let mut language_index = Language::ALL
        .iter()
        .position(|&language| language == Language::English)
        .expect("English is active");
    for _ in 0..Language::ALL.len() {
        press(&ctx, &mut app, Key::L);
        language_index = (language_index + 1) % Language::ALL.len();
        assert_eq!(app.language(), Language::ALL[language_index]);
    }
    assert_eq!(app.language(), Language::English);

    press(&ctx, &mut app, Key::S);
    assert_eq!(harness.shared.lock().expect("lock").scan_calls, 1);
    assert_eq!(app.lights().len(), 1);
    assert_eq!(backend_calls(&harness), 0);

    press(&ctx, &mut app, Key::Num1);
    assert_eq!(app.selected_address(), Some(A));

    app.set_color_rgb([0, 255, 0]);
    press(&ctx, &mut app, Key::C);
    assert_eq!(
        last_applied(&harness),
        Some((A.into(), WantedState::Color(0, 255, 0)))
    );

    app.set_brightness(50);
    press(&ctx, &mut app, Key::B);
    assert_eq!(
        last_applied(&harness),
        Some((A.into(), WantedState::Color(0, 128, 0)))
    );

    app.set_effect_values(53, 25, 60);
    let before = backend_calls(&harness);
    press(&ctx, &mut app, Key::E);
    assert!(app.pending_effect().is_some());
    assert_eq!(backend_calls(&harness), before);
    press(&ctx, &mut app, Key::Y);
    assert!(app.pending_effect().is_none());
    assert_eq!(
        last_applied(&harness),
        Some((A.into(), WantedState::Effect(53, 60, 25)))
    );

    press(&ctx, &mut app, Key::P);
    assert_eq!(last_applied(&harness), Some((A.into(), WantedState::Off)));
    press(&ctx, &mut app, Key::P);
    assert_eq!(
        last_applied(&harness),
        Some((A.into(), WantedState::Effect(53, 60, 25)))
    );

    // Every enabled language and both theme palettes render without panicking.
    for &language in Language::ALL {
        app.set_language(language);
        let output = ctx.run_ui(eframe::egui::RawInput::default(), |ui| app.render(ui));
        assert!(!output.shapes.is_empty());
        output.drop_without_applying_deltas();
    }
    harness.finish();
}

#[test]
fn live_state_helpers_include_prd_status_fields() {
    // The state sent by the engine maps into the public row model used by the UI.
    let harness = start(vec![light(A, "MELK-OF10", true, Some(-40))]);
    let mut app = scanned_and_selected(&harness);
    app.apply_color();
    wait_idle(&mut app);
    let state = app.lights()[0].state.clone().expect("state");
    assert_eq!(state.address, A);
    let expected = State {
        paused: false,
        lights: vec![melk_led_sync_ipc::LightState {
            address: A.into(),
            alias: None,
            connected: true,
            enabled: true,
            mode: Some(Mode::Fixed("#ffffff".into(), 100)),
        }],
    };
    assert_eq!(state, expected.lights[0]);
    harness.finish();
}

fn find_text_center(output: &eframe::egui::FullOutput, needle: &str) -> Option<eframe::egui::Pos2> {
    fn visit(
        shape: &eframe::egui::epaint::Shape,
        needle: &str,
        found: &mut Option<eframe::egui::Pos2>,
    ) {
        match shape {
            eframe::egui::epaint::Shape::Text(text) => {
                if text.galley.text().trim() == needle {
                    *found = Some(text.pos + text.galley.rect.center().to_vec2());
                }
            }
            eframe::egui::epaint::Shape::Vec(shapes) => {
                for shape in shapes {
                    visit(shape, needle, found);
                }
            }
            _ => {}
        }
    }
    let mut found = None;
    for clipped in &output.shapes {
        visit(&clipped.shape, needle, &mut found);
    }
    found
}

fn click_at(ctx: &eframe::egui::Context, app: &mut LiveApp, pos: eframe::egui::Pos2) {
    let input = eframe::egui::RawInput {
        events: vec![
            eframe::egui::Event::PointerMoved(pos),
            eframe::egui::Event::PointerButton {
                pos,
                button: eframe::egui::PointerButton::Primary,
                pressed: true,
                modifiers: eframe::egui::Modifiers::NONE,
            },
            eframe::egui::Event::PointerButton {
                pos,
                button: eframe::egui::PointerButton::Primary,
                pressed: false,
                modifiers: eframe::egui::Modifiers::NONE,
            },
        ],
        ..Default::default()
    };
    ctx.run_ui(input, |ui| app.render(ui))
        .drop_without_applying_deltas();
}

#[test]
fn compact_language_picker_switches_live_without_control_side_effects() {
    use eframe::egui::Context;
    let harness = start(vec![light(A, "MELK-OF10", true, Some(-40))]);
    let mut app = scanned_and_selected(&harness);
    let ctx = Context::default();
    let scans_before = harness.shared.lock().expect("lock").scan_calls;
    let before_lights = app.lights().to_vec();
    let before_selected = app.selected_address().map(str::to_owned);

    let first = ctx.run_ui(eframe::egui::RawInput::default(), |ui| app.render(ui));
    assert!(
        find_text_center(&first, "Français").is_none(),
        "other native names stay inside the compact picker"
    );
    let picker = find_text_center(&first, "English").expect("selected native language");
    first.drop_without_applying_deltas();

    click_at(&ctx, &mut app, picker);
    let opened = ctx.run_ui(eframe::egui::RawInput::default(), |ui| app.render(ui));
    let target = find_text_center(&opened, "Français").expect("native language menu item");
    opened.drop_without_applying_deltas();

    click_at(&ctx, &mut app, target);
    wait_idle_rendering(&ctx, &mut app);

    assert_eq!(app.language(), Language::from_locale("fr_FR.UTF-8"));
    assert_eq!(app.lights(), before_lights.as_slice());
    assert_eq!(app.selected_address().map(str::to_owned), before_selected);
    assert_eq!(backend_calls(&harness), 0, "language switch never writes");
    assert_eq!(apply_count(&harness), 0, "language switch never writes");
    assert_eq!(
        harness.shared.lock().expect("lock").scan_calls,
        scans_before,
        "language switch never rescans"
    );
    harness.finish();
}

#[test]
fn compact_picker_fits_minimum_and_default_live_windows() {
    use eframe::egui::{Context, Pos2, RawInput, Rect, Vec2};
    let harness = start(vec![light(A, "MELK-OF10", true, Some(-40))]);
    for (width, height) in [(720.0, 520.0), (900.0, 640.0)] {
        let screen = Rect::from_min_size(Pos2::ZERO, Vec2::new(width, height));
        let ctx = Context::default();
        let mut app = LiveApp::with_runtime_root(Language::English, harness.root.clone());
        wait_idle(&mut app);
        let input = RawInput {
            screen_rect: Some(screen),
            ..Default::default()
        };
        let first = ctx.run_ui(input, |ui| app.render(ui));
        let picker = find_text_center(&first, "English").expect("native picker label");
        assert!(
            screen.contains(picker),
            "{width}x{height}: picker {picker:?} outside {screen:?}"
        );
        first.drop_without_applying_deltas();

        let click = RawInput {
            screen_rect: Some(screen),
            events: vec![
                eframe::egui::Event::PointerMoved(picker),
                eframe::egui::Event::PointerButton {
                    pos: picker,
                    button: eframe::egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: eframe::egui::Modifiers::NONE,
                },
                eframe::egui::Event::PointerButton {
                    pos: picker,
                    button: eframe::egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: eframe::egui::Modifiers::NONE,
                },
            ],
            ..Default::default()
        };
        ctx.run_ui(click, |ui| app.render(ui))
            .drop_without_applying_deltas();
        let opened = ctx.run_ui(
            RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            },
            |ui| app.render(ui),
        );
        let last = find_text_center(&opened, "한국어").expect("last native menu item");
        assert!(
            screen.contains(last),
            "{width}x{height}: last menu item {last:?} outside {screen:?}"
        );
        opened.drop_without_applying_deltas();
    }
    harness.finish();
}
