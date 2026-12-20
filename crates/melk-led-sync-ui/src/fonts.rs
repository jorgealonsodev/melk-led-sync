//! Optional local system CJK font fallback for both windows.
//!
//! The binary ships no font files and never downloads anything. When Linux has
//! Noto Sans CJK installed, its Simplified Chinese face (index 2 of the TTC,
//! which also covers Han, kana and Hangul) is added as the lowest-priority
//! proportional and monospace fallback. Absence is ignored.

use std::sync::{Arc, OnceLock};

use eframe::egui::{self, FontData, FontFamily, FontInsert, FontPriority, InsertFontFamily};

const CJK_FONT_NAME: &str = "system-noto-sans-cjk";
const CJK_FACE_INDEX: u32 = 2;
const SYSTEM_CJK_FONT_PATHS: &[&str] = &[
    "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/google-noto-cjk/NotoSansCJK-Regular.ttc",
];

type FontBlob = Arc<dyn AsRef<[u8]> + Send + Sync>;

/// Adds the local system CJK fallback to `ctx` when the font file is readable.
pub(crate) fn install_system_fallback(ctx: &egui::Context) -> bool {
    install_cjk_blob(ctx, load_system_cjk_blob())
}

fn install_cjk_blob(ctx: &egui::Context, blob: Option<FontBlob>) -> bool {
    let Some(blob) = blob else {
        return false;
    };
    ctx.add_font(cjk_font_insert(blob));
    true
}

fn cjk_font_insert(blob: FontBlob) -> FontInsert {
    let data = FontData::from_blob(blob, CJK_FACE_INDEX);
    FontInsert::new(
        CJK_FONT_NAME,
        data,
        vec![
            InsertFontFamily {
                family: FontFamily::Proportional,
                priority: FontPriority::Lowest,
            },
            InsertFontFamily {
                family: FontFamily::Monospace,
                priority: FontPriority::Lowest,
            },
        ],
    )
}

fn load_system_cjk_blob() -> Option<FontBlob> {
    static BLOB: OnceLock<Option<FontBlob>> = OnceLock::new();
    BLOB.get_or_init(|| load_cjk_blob_from_paths(SYSTEM_CJK_FONT_PATHS))
        .clone()
}

fn load_cjk_blob_from_paths(paths: &[&str]) -> Option<FontBlob> {
    for path in paths {
        if let Ok(bytes) = std::fs::read(path)
            && !bytes.is_empty()
        {
            let blob: FontBlob = Arc::new(bytes);
            return Some(blob);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_system_font_is_graceful() {
        let missing = load_cjk_blob_from_paths(&["/definitely/missing/NotoSansCJK-Regular.ttc"]);
        assert!(missing.is_none());
        let ctx = egui::Context::default();
        assert!(!install_cjk_blob(&ctx, missing));
        let output = ctx.run_ui(egui::RawInput::default(), |ui| {
            ui.label("still renders");
        });
        assert!(!output.shapes.is_empty());
        output.drop_without_applying_deltas();
    }

    #[test]
    fn active_russian_and_cjk_catalogs_have_required_glyphs() {
        let russian = crate::Language::from_locale("ru_RU.UTF-8");
        let russian_text = crate::live::live_text(russian, crate::live::LiveTx::ThisLightShows);
        assert!(
            russian_text
                .chars()
                .any(|ch| ('\u{0400}'..='\u{04FF}').contains(&ch)),
            "Russian catalog must be active: {russian_text:?}"
        );

        let cjk_blob = load_system_cjk_blob();
        let ctx = egui::Context::default();
        if let Some(blob) = cjk_blob.clone() {
            assert!(install_cjk_blob(&ctx, Some(blob)));
        }
        let output = ctx.run_ui(egui::RawInput::default(), |ui| {
            ui.label("melk-led-sync");
        });
        output.drop_without_applying_deltas();

        for &language in crate::Language::ALL {
            let is_cjk = matches!(
                language,
                crate::Language::ChineseSimplified
                    | crate::Language::Japanese
                    | crate::Language::Korean
            );
            if is_cjk && cjk_blob.is_none() {
                continue;
            }
            for &key in crate::Tx::ALL {
                let text = crate::text(language, key);
                assert!(
                    ctx.fonts_mut(|fonts| {
                        fonts.has_glyphs(&egui::FontId::proportional(16.0), text)
                    }),
                    "{} {:?} has uncovered glyphs: {text:?}",
                    language.code(),
                    key
                );
            }
            for &key in crate::live::LiveTx::ALL {
                let text = crate::live::live_text(language, key);
                assert!(
                    ctx.fonts_mut(|fonts| {
                        fonts.has_glyphs(&egui::FontId::proportional(16.0), text)
                    }),
                    "{} {:?} has uncovered glyphs: {text:?}",
                    language.code(),
                    key
                );
            }
        }
    }

    #[test]
    fn cjk_face_uses_the_system_collection_index() {
        let blob: FontBlob = Arc::new(vec![0_u8; 4]);
        let insert = cjk_font_insert(blob);
        assert_eq!(insert.data.index, CJK_FACE_INDEX);
        assert_eq!(CJK_FACE_INDEX, 2);
        assert_eq!(insert.families.len(), 2);
    }

    #[test]
    fn installed_system_fallback_covers_cjk_when_present() {
        let Some(blob) = load_system_cjk_blob() else {
            return;
        };
        let ctx = egui::Context::default();
        assert!(install_cjk_blob(&ctx, Some(blob)));
        let output = ctx.run_ui(egui::RawInput::default(), |ui| {
            ui.label("你好こんにちは안녕");
        });
        assert!(!output.shapes.is_empty());
        output.drop_without_applying_deltas();
        assert!(
            ctx.fonts_mut(|fonts| {
                fonts.has_glyphs(&egui::FontId::proportional(16.0), "你好こんにちは안녕")
            }),
            "system CJK fallback must cover Han, kana and Hangul"
        );
    }
}
