//! Lightweight targeted `FontSystem` builder.
//!
//! Instead of scanning all 400+ system fonts on startup, loads only the UI and
//! Japanese fonts required for lyrics and the notch card (via `mmap`), keeping
//! cold start instant and heap usage minimal.

#[cfg(feature = "software")]
pub fn create_font_system() -> cosmic_text::FontSystem {
    use cosmic_text::{FontSystem, fontdb};

    let mut db = fontdb::Database::new();
    #[cfg(windows)]
    let candidates = [
        r"C:\Windows\Fonts\SegUIVar.ttf",
        r"C:\Windows\Fonts\segoeui.ttf",
        r"C:\Windows\Fonts\segoeuib.ttf",
        r"C:\Windows\Fonts\segoeuii.ttf",
        r"C:\Windows\Fonts\segoeuiz.ttf",
        // Japanese fallback
        r"C:\Windows\Fonts\YuGothR.ttc",
        r"C:\Windows\Fonts\YuGothB.ttc",
        r"C:\Windows\Fonts\meiryo.ttc",
        r"C:\Windows\Fonts\msgothic.ttc",
        // Korean fallback (Hangul)
        r"C:\Windows\Fonts\malgun.ttf",
        r"C:\Windows\Fonts\malgunbd.ttf",
        // Chinese fallback (Simplified / Traditional)
        r"C:\Windows\Fonts\msyh.ttc",
        r"C:\Windows\Fonts\msyhbd.ttc",
        r"C:\Windows\Fonts\msjh.ttc",
        r"C:\Windows\Fonts\msjhbd.ttc",
    ];
    #[cfg(not(windows))]
    let candidates = [
        "/usr/share/fonts/noto/NotoSans-Regular.ttf",
        "/usr/share/fonts/noto/NotoSans-Bold.ttf",
        "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/noto-cjk/NotoSansCJK-Bold.ttc",
    ];

    let mut loaded = 0usize;
    for path in candidates {
        if std::path::Path::new(path).is_file() && db.load_font_file(path).is_ok() {
            loaded += 1;
        }
    }
    if loaded == 0 {
        db.load_system_fonts();
    }
    db.set_sans_serif_family("Segoe UI Variable Display");
    let locale = sys_locale_or_en();
    FontSystem::new_with_locale_and_db(locale, db)
}

#[cfg(feature = "software")]
fn sys_locale_or_en() -> String {
    std::env::var("LANG")
        .ok()
        .and_then(|s| s.split('.').next().map(str::to_owned))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "en-US".to_owned())
}
