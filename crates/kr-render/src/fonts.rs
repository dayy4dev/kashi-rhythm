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
        // Single bold CJK fallback per script to keep fontdb memory low.
        r"C:\Windows\Fonts\YuGothB.ttc",
        r"C:\Windows\Fonts\malgunbd.ttf",
        r"C:\Windows\Fonts\msyhbd.ttc",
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
pub fn ensure_template_fonts(
    font_system: &mut cosmic_text::FontSystem,
    template: kr_core::config::EditTemplate,
    loaded_bits: &mut u8,
) {
    use kr_core::config::EditTemplate;

    const BIT_BAHNSCHRIFT: u8 = 1 << 0;
    const BIT_IMPACT: u8 = 1 << 1;
    const BIT_HAND: u8 = 1 << 2;
    const BIT_GEORGIA: u8 = 1 << 3;

    #[cfg(windows)]
    let load_paths = |db: &mut cosmic_text::fontdb::Database, paths: &[&str]| {
        for path in paths {
            if std::path::Path::new(path).is_file() {
                let _ = db.load_font_file(path);
            }
        }
    };

    match template {
        EditTemplate::Original => {}
        EditTemplate::Block => {
            if (*loaded_bits & BIT_BAHNSCHRIFT) == 0 {
                #[cfg(windows)]
                load_paths(font_system.db_mut(), &[r"C:\Windows\Fonts\bahnschrift.ttf"]);
                *loaded_bits |= BIT_BAHNSCHRIFT;
            }
            if (*loaded_bits & BIT_IMPACT) == 0 {
                #[cfg(windows)]
                load_paths(font_system.db_mut(), &[r"C:\Windows\Fonts\impact.ttf"]);
                *loaded_bits |= BIT_IMPACT;
            }
        }
        EditTemplate::Paper => {
            if (*loaded_bits & BIT_HAND) == 0 {
                #[cfg(windows)]
                load_paths(
                    font_system.db_mut(),
                    &[
                        r"C:\Windows\Fonts\Inkfree.ttf",
                        r"C:\Windows\Fonts\segoepr.ttf",
                        r"C:\Windows\Fonts\segoeprb.ttf",
                    ],
                );
                *loaded_bits |= BIT_HAND;
            }
        }
        EditTemplate::Editorial => {
            if (*loaded_bits & BIT_BAHNSCHRIFT) == 0 {
                #[cfg(windows)]
                load_paths(font_system.db_mut(), &[r"C:\Windows\Fonts\bahnschrift.ttf"]);
                *loaded_bits |= BIT_BAHNSCHRIFT;
            }
            if (*loaded_bits & BIT_GEORGIA) == 0 {
                #[cfg(windows)]
                load_paths(
                    font_system.db_mut(),
                    &[
                        r"C:\Windows\Fonts\georgia.ttf",
                        r"C:\Windows\Fonts\georgiab.ttf",
                        r"C:\Windows\Fonts\georgiai.ttf",
                    ],
                );
                *loaded_bits |= BIT_GEORGIA;
            }
        }
    }
    #[cfg(not(windows))]
    let _ = font_system;
}

#[cfg(feature = "software")]
pub fn pick_installed_family(
    font_system: &cosmic_text::FontSystem,
    candidates: &[&'static str],
    fallback: &'static str,
) -> &'static str {
    for &name in candidates {
        let found = font_system.db().faces().any(|face| {
            face.families
                .iter()
                .any(|(fam, _)| fam.eq_ignore_ascii_case(name))
        });
        if found {
            return name;
        }
    }
    fallback
}

#[cfg(feature = "software")]
fn sys_locale_or_en() -> String {
    std::env::var("LANG")
        .ok()
        .and_then(|s| s.split('.').next().map(str::to_owned))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "en-US".to_owned())
}
