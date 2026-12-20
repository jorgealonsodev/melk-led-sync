use melk_led_sync_ui::live::{LiveTx, live_text};
use melk_led_sync_ui::{Language, Tx, text};

#[test]
fn existing_demo_strings_are_preserved_in_english_and_spanish() {
    let expected = [
        (Tx::DemoBadge, "Preview demo", "Demo de vista previa"),
        (
            Tx::DemoNotice,
            "This window uses no Bluetooth or screen capture; changes stay local.",
            "Esta demo funciona sin Bluetooth ni captura de pantalla; los cambios son locales.",
        ),
        (Tx::Overview, "Monitors", "Pantallas"),
        (Tx::MonitorLeft, "Left", "Izquierda"),
        (Tx::MonitorRight, "Right", "Derecha"),
        (Tx::NoScreen, "No screen", "Sin pantalla"),
        (Tx::ThisLightShows, "This light shows", "Esta luz muestra"),
        (Tx::FixedColor, "Fixed color", "Color fijo"),
        (Tx::LightEffects, "Light effects", "Efectos de la luz"),
        (Tx::Ambilight, "Ambilight", "Ambilight"),
        (Tx::On, "On", "Encendida"),
        (Tx::Off, "Off", "Apagada"),
        (Tx::Power, "Power", "Encendido"),
        (Tx::Selected, "Editing", "Editando"),
        (Tx::Brightness, "Brightness", "Brillo"),
        (Tx::Color, "Color", "Color"),
        (Tx::PresetWarmWhite, "Warm white", "Blanco cálido"),
        (Tx::PresetRed, "Red", "Rojo"),
        (Tx::PresetOrange, "Orange", "Naranja"),
        (Tx::PresetGreen, "Green", "Verde"),
        (Tx::PresetBlue, "Blue", "Azul"),
        (Tx::PresetViolet, "Violet", "Violeta"),
        (Tx::Effect, "Effect", "Efecto"),
        (Tx::Speed, "Speed", "Velocidad"),
        (Tx::Profile, "Profile", "Perfil"),
        (Tx::Saturation, "Saturation", "Saturación"),
        (Tx::Smoothing, "Smoothing", "Suavizado"),
        (Tx::Balanced, "Balanced", "Equilibrado"),
        (Tx::Vivid, "Vivid", "Vívido"),
        (Tx::Cinema, "Cinema", "Cine"),
        (Tx::EffectRainbowUp, "Rainbow up", "Arcoíris ascendente"),
        (Tx::EffectFire, "Fire", "Fuego"),
        (Tx::EffectChase, "Chase", "Persecución"),
        (Tx::EffectPulseFlash, "Pulse flash", "Pulso destellante"),
        (
            Tx::FlashWarning,
            "This effect may flash. No light is driven in this preview.",
            "Este efecto puede destellar. Ninguna luz se controla en esta vista previa.",
        ),
        (
            Tx::SimulatedPreview,
            "Simulated preview",
            "Vista previa simulada",
        ),
        (
            Tx::NoCaptureNote,
            "No screen capture is running; ambient color is illustrative.",
            "No hay captura de pantalla activa; el color ambiental es ilustrativo.",
        ),
        (Tx::ApplyToAll, "Apply to all", "Aplicar a todas"),
        (
            Tx::AppliedToAll,
            "Applied to all eligible lights.",
            "Aplicado a todas las luces compatibles.",
        ),
        (
            Tx::ApplySkipped,
            "Skipped lights without a screen (Ambilight needs a screen).",
            "Se omitieron las luces sin pantalla (Ambilight necesita una pantalla).",
        ),
        (
            Tx::ShortcutsHint,
            "Keys: 1–3 select · P power · L language · A apply to all",
            "Teclas: 1–3 seleccionar · P encender/apagar · L idioma · A aplicar a todas",
        ),
    ];
    for (key, english, spanish) in expected {
        assert_eq!(text(Language::English, key), english, "{key:?} en");
        assert_eq!(text(Language::Spanish, key), spanish, "{key:?} es");
    }
}

#[test]
fn existing_live_strings_are_preserved_in_english_and_spanish() {
    let expected = [
        (
            LiveTx::NoLightsFound,
            "No lights found.",
            "No se encontraron luces.",
        ),
        (
            LiveTx::CheckPower,
            "Check power, close the phone app.",
            "Comprueba la alimentación y cierra la aplicación del móvil.",
        ),
        (LiveTx::SearchAgain, "Search again", "Buscar de nuevo"),
        (
            LiveTx::NoSupportedLights,
            "No supported lights found; other models are shown as untested.",
            "No se encontraron luces compatibles; otros modelos aparecen sin probar.",
        ),
        (LiveTx::ScannedLights, "Nearby lights", "Luces cercanas"),
        (
            LiveTx::PressScan,
            "Search for nearby lights to begin.",
            "Busca luces cercanas para empezar.",
        ),
        (LiveTx::Scan, "Search", "Buscar"),
        (LiveTx::Scanning, "Searching…", "Buscando…"),
        (
            LiveTx::LoadingState,
            "Loading engine state…",
            "Cargando estado del motor…",
        ),
        (
            LiveTx::StateLoaded,
            "Engine state loaded.",
            "Estado del motor cargado.",
        ),
        (
            LiveTx::ThisLightShows,
            "This light shows",
            "Esta luz muestra",
        ),
        (LiveTx::FixedColor, "Fixed color", "Color fijo"),
        (LiveTx::LightEffects, "Light effects", "Efectos de la luz"),
        (LiveTx::Brightness, "Brightness", "Brillo"),
        (LiveTx::Speed, "Speed", "Velocidad"),
        (LiveTx::EffectNumber, "Effect number", "Número de efecto"),
        (LiveTx::Color, "Color", "Color"),
        (LiveTx::Hex, "Hex", "Hex"),
        (LiveTx::ApplyColor, "Apply color", "Aplicar color"),
        (
            LiveTx::ApplyBrightness,
            "Apply brightness",
            "Aplicar brillo",
        ),
        (LiveTx::ApplyEffect, "Apply effect", "Aplicar efecto"),
        (
            LiveTx::EffectWarning,
            "Effects may flash. Confirmation is required before sending any effect.",
            "Los efectos pueden destellar. Hay que confirmar antes de enviar cualquier efecto.",
        ),
        (
            LiveTx::EffectConfirmQuestion,
            "This effect may flash. Send it to the selected light?",
            "Este efecto puede destellar. ¿Enviarlo a la luz seleccionada?",
        ),
        (LiveTx::ConfirmEffect, "Confirm effect", "Confirmar efecto"),
        (LiveTx::Cancel, "Cancel", "Cancelar"),
        (
            LiveTx::Cancelled,
            "Cancelled; nothing was sent.",
            "Cancelado; no se envió nada.",
        ),
        (
            LiveTx::SelectLightFirst,
            "Select a supported light first.",
            "Selecciona primero una luz compatible.",
        ),
        (LiveTx::Select, "Select", "Seleccionar"),
        (LiveTx::Selected, "Selected", "Seleccionada"),
        (LiveTx::Supported, "Supported", "Compatible"),
        (LiveTx::Untested, "Untested", "Sin probar"),
        (
            LiveTx::MultipleMatches,
            "Multiple matches",
            "Varias coincidencias",
        ),
        (LiveTx::Name, "Name", "Nombre"),
        (LiveTx::Address, "Address", "Dirección"),
        (LiveTx::Signal, "Signal", "Señal"),
        (LiveTx::Power, "Power", "Encendido"),
        (LiveTx::PowerOn, "Turn on", "Encender"),
        (LiveTx::PowerOff, "Turn off", "Apagar"),
        (LiveTx::On, "On", "Encendida"),
        (LiveTx::Off, "Off", "Apagada"),
        (LiveTx::Connected, "Connected", "Conectada"),
        (LiveTx::Reconnecting, "Reconnecting…", "Reconectando…"),
        (LiveTx::NotLinked, "Not controlled yet", "Aún sin controlar"),
        (LiveTx::NoModeYet, "No mode yet", "Sin modo todavía"),
        (
            LiveTx::ChooseModeFirst,
            "Apply a color or effect first; brightness needs an active mode.",
            "Aplica primero un color o efecto; el brillo necesita un modo activo.",
        ),
        (
            LiveTx::SavedForPowerOn,
            "Saved. It will apply when the light is on.",
            "Guardado. Se aplicará cuando la luz esté encendida.",
        ),
        (
            LiveTx::SentToLight,
            "Sent to the light and confirmed by the engine.",
            "Enviado a la luz y confirmado por el motor.",
        ),
        (
            LiveTx::EngineAccepted,
            "Accepted by the engine.",
            "Aceptado por el motor.",
        ),
        (
            LiveTx::EngineAcceptedUnconfirmed,
            "Accepted by the engine; the light has not confirmed it.",
            "Aceptado por el motor; la luz no lo ha confirmado.",
        ),
        (
            LiveTx::LightIsOff,
            "The light is off.",
            "La luz está apagada.",
        ),
        (
            LiveTx::LightIsOn,
            "The light is on.",
            "La luz está encendida.",
        ),
        (
            LiveTx::EngineMarkedOnUnconfirmed,
            "The engine marked it on; the light has not confirmed it.",
            "El motor la marcó como encendida; la luz no lo ha confirmado.",
        ),
        (
            LiveTx::NoConfirmation,
            "The engine did not confirm the command. The light may or may not have changed; check it before trying again.",
            "El motor no confirmó el comando. La luz puede o no haber cambiado; compruébala antes de reintentar.",
        ),
        (
            LiveTx::CommandNotSent,
            "The command was not sent.",
            "No se envió el comando.",
        ),
        (
            LiveTx::InvalidColor,
            "Enter a color as #rrggbb.",
            "Introduce un color como #rrggbb.",
        ),
        (
            LiveTx::InvalidEffect,
            "Effect number must be 1–220, speed and brightness 0–100.",
            "El número de efecto debe ser 1–220; velocidad y brillo, 0–100.",
        ),
        (
            LiveTx::SelectionChanged,
            "The selected light changed; review the effect again.",
            "La luz seleccionada cambió; revisa el efecto de nuevo.",
        ),
        (
            LiveTx::KeyboardHint,
            "Keys: S search · 1–9 select · P power · C color · B brightness · E effect · Y confirm · Esc cancel · L language",
            "Teclas: S buscar · 1–9 seleccionar · P encender/apagar · C color · B brillo · E efecto · Y confirmar · Esc cancelar · L idioma",
        ),
        (
            LiveTx::ScopeNote,
            "Initial manual control: fixed color, effects, brightness and power. Ambilight, assignments and persistence are not part of this window yet.",
            "Control manual inicial: color fijo, efectos, brillo y encendido. Ambilight, asignaciones y persistencia todavía no forman parte de esta ventana.",
        ),
        (LiveTx::PresetWarmWhite, "Warm white", "Blanco cálido"),
        (LiveTx::PresetWhite, "White", "Blanco"),
        (LiveTx::PresetRed, "Red", "Rojo"),
        (LiveTx::PresetOrange, "Orange", "Naranja"),
        (LiveTx::PresetYellow, "Yellow", "Amarillo"),
        (LiveTx::PresetGreen, "Green", "Verde"),
        (LiveTx::PresetCyan, "Cyan", "Cian"),
        (LiveTx::PresetBlue, "Blue", "Azul"),
        (LiveTx::PresetViolet, "Violet", "Violeta"),
        (LiveTx::PresetPink, "Pink", "Rosa"),
        (LiveTx::PresetMagenta, "Magenta", "Magenta"),
        (LiveTx::PresetIce, "Ice", "Hielo"),
        (
            LiveTx::ErrorMissingRuntimeDir,
            "XDG_RUNTIME_DIR is not set. Start the app from your Linux desktop session.",
            "XDG_RUNTIME_DIR no está definido. Inicia la aplicación desde tu sesión de escritorio Linux.",
        ),
        (
            LiveTx::ErrorInsecureRuntimeDir,
            "The runtime directory is not private to your user (mode 0700 required).",
            "El directorio de ejecución no es privado para tu usuario (se requiere modo 0700).",
        ),
        (
            LiveTx::ErrorStartFailed,
            "Could not start the background engine. Check the installation and try again.",
            "No se pudo iniciar el motor en segundo plano. Comprueba la instalación e inténtalo de nuevo.",
        ),
        (
            LiveTx::ErrorStartTimeout,
            "The background engine did not answer in time. Try again.",
            "El motor en segundo plano no respondió a tiempo. Inténtalo de nuevo.",
        ),
        (
            LiveTx::ErrorTimeout,
            "The engine did not answer in time. Try again.",
            "El motor no respondió a tiempo. Inténtalo de nuevo.",
        ),
        (
            LiveTx::ErrorConnection,
            "Could not reach the local engine. Try again.",
            "No se pudo conectar con el motor local. Inténtalo de nuevo.",
        ),
        (
            LiveTx::ErrorVersionMismatch,
            "The running engine has an incompatible version. Close it and try again.",
            "El motor en ejecución tiene una versión incompatible. Ciérralo e inténtalo de nuevo.",
        ),
        (
            LiveTx::ErrorMessageTooLarge,
            "A message was too large for the local channel.",
            "Un mensaje superó el tamaño del canal local.",
        ),
        (
            LiveTx::ErrorMalformed,
            "The local channel returned a malformed message.",
            "El canal local devolvió un mensaje mal formado.",
        ),
        (
            LiveTx::ErrorUnexpectedResponse,
            "The engine returned an unexpected response.",
            "El motor devolvió una respuesta inesperada.",
        ),
        (
            LiveTx::ErrorNotFound,
            "The light was not found. Search again and select a supported light.",
            "No se encontró la luz. Busca de nuevo y selecciona una luz compatible.",
        ),
        (
            LiveTx::ErrorInvalidArgument,
            "The engine rejected the request values.",
            "El motor rechazó los valores solicitados.",
        ),
        (
            LiveTx::ErrorConflict,
            "The request conflicts with the current light state.",
            "La solicitud entra en conflicto con el estado actual de la luz.",
        ),
        (
            LiveTx::ErrorBluetoothUnavailable,
            "The light did not confirm the command. It may not have received it; check that Bluetooth and the light are on, then try again.",
            "La luz no confirmó el comando. Puede que no lo haya recibido; comprueba que el Bluetooth y la luz estén encendidos e inténtalo de nuevo.",
        ),
        (
            LiveTx::ErrorConfirmationRequired,
            "This effect needs explicit confirmation first.",
            "Este efecto necesita confirmación explícita primero.",
        ),
        (
            LiveTx::ErrorWorkerStopped,
            "The background worker stopped. Reopen the window and try again.",
            "El trabajador en segundo plano se detuvo. Vuelve a abrir la ventana e inténtalo de nuevo.",
        ),
    ];
    for (key, english, spanish) in expected {
        assert_eq!(live_text(Language::English, key), english, "{key:?} en");
        assert_eq!(live_text(Language::Spanish, key), spanish, "{key:?} es");
    }
}
