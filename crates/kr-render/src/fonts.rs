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
    ];
    #[cfg(not(windows))]
    let candidates = [
        "/usr/share/fonts/noto/NotoSans-Regular.ttf",
        "/usr/share/fonts/noto/NotoSans-Bold.ttf",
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
pub fn ensure_script_fonts(
    font_system: &mut cosmic_text::FontSystem,
    text: &str,
    loaded_bits: &mut u8,
) -> bool {
    const BIT_JP: u8 = 1 << 0;
    const BIT_KR: u8 = 1 << 1;
    const BIT_ZH: u8 = 1 << 2;

    if (*loaded_bits & (BIT_JP | BIT_KR | BIT_ZH)) == (BIT_JP | BIT_KR | BIT_ZH) || text.is_ascii()
    {
        return false;
    }

    let mut need_kana = false;
    let mut need_kr = false;
    let mut need_han = false;
    for ch in text.chars() {
        match ch {
            '\u{3040}'..='\u{30FF}' | '\u{31F0}'..='\u{31FF}' => need_kana = true,
            '\u{AC00}'..='\u{D7AF}' | '\u{1100}'..='\u{11FF}' | '\u{3130}'..='\u{318F}' => {
                need_kr = true
            }
            '\u{4E00}'..='\u{9FFF}' | '\u{3400}'..='\u{4DBF}' => need_han = true,
            _ => {}
        }
    }

    let mut changed = false;
    #[cfg(windows)]
    let load_one = |db: &mut cosmic_text::fontdb::Database, path: &str| {
        if std::path::Path::new(path).is_file() {
            let _ = db.load_font_file(path);
        }
    };
    #[cfg(not(windows))]
    let load_one = |db: &mut cosmic_text::fontdb::Database, path: &str| {
        if std::path::Path::new(path).is_file() {
            let _ = db.load_font_file(path);
        }
    };

    if (need_kana || need_han) && (*loaded_bits & BIT_JP) == 0 {
        #[cfg(windows)]
        load_one(font_system.db_mut(), r"C:\Windows\Fonts\YuGothB.ttc");
        #[cfg(not(windows))]
        load_one(
            font_system.db_mut(),
            "/usr/share/fonts/noto-cjk/NotoSansCJK-Bold.ttc",
        );
        *loaded_bits |= BIT_JP;
        changed = true;
    }
    if need_kr && (*loaded_bits & BIT_KR) == 0 {
        #[cfg(windows)]
        load_one(font_system.db_mut(), r"C:\Windows\Fonts\malgunbd.ttf");
        #[cfg(not(windows))]
        load_one(
            font_system.db_mut(),
            "/usr/share/fonts/noto-cjk/NotoSansCJK-Bold.ttc",
        );
        *loaded_bits |= BIT_KR;
        changed = true;
    }
    if need_han && !need_kana && (*loaded_bits & BIT_ZH) == 0 {
        #[cfg(windows)]
        load_one(font_system.db_mut(), r"C:\Windows\Fonts\msyhbd.ttc");
        #[cfg(not(windows))]
        load_one(
            font_system.db_mut(),
            "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
        );
        *loaded_bits |= BIT_ZH;
        changed = true;
    }
    changed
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
pub fn ensure_user_font(
    font_system: &mut cosmic_text::FontSystem,
    family: &str,
    loaded_families: &mut std::collections::HashSet<String>,
) -> bool {
    let trimmed = family.trim();
    if trimmed.is_empty() {
        return false;
    }
    let key = trimmed.to_ascii_lowercase();
    if !loaded_families.insert(key.clone()) {
        return false;
    }
    let already_loaded = font_system.db().faces().any(|face| {
        face.families
            .iter()
            .any(|(fam, _)| fam.eq_ignore_ascii_case(trimmed))
    });
    if already_loaded {
        return false;
    }
    let before = font_system.db().faces().count();
    #[cfg(windows)]
    load_windows_font_family(font_system.db_mut(), &key);
    #[cfg(not(windows))]
    {
        if loaded_families.len() == 1 {
            font_system.db_mut().load_system_fonts();
        }
    }
    font_system.db().faces().count() > before
}

#[cfg(all(feature = "software", windows))]
fn strip_font_registry_suffix(name: &str) -> &str {
    let mut s = name.trim();
    for suffix in ["(TrueType)", "(OpenType)", "(All res)", "(WGL4)"] {
        if let Some(prefix) = s.strip_suffix(suffix) {
            s = prefix.trim();
        }
    }
    s
}

#[cfg(all(feature = "software", windows))]
fn strip_weight_suffix(family_lc: &str) -> Option<&str> {
    const SUFFIXES: &[&str] = &[
        " extralight",
        " ultrabold",
        " extrabold",
        " semibold",
        " demibold",
        " condensed",
        " expanded",
        " display",
        " regular",
        " medium",
        " italic",
        " light",
        " black",
        " heavy",
        " thin",
        " bold",
        " text",
    ];
    for suf in SUFFIXES {
        if let Some(base) = family_lc.strip_suffix(suf) {
            let trimmed = base.trim();
            if !trimmed.is_empty() {
                return Some(trimmed);
            }
        }
    }
    None
}

#[cfg(all(feature = "software", windows))]
fn compact_alnum(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

#[cfg(all(feature = "software", windows))]
fn weight_priority(entry_lc: &str) -> u8 {
    // Load core weights first so large multi-weight families stay small in memory.
    if entry_lc.contains("regular") && !entry_lc.contains("italic") {
        0
    } else if entry_lc.contains("regularitalic") || entry_lc.ends_with("italic") {
        if entry_lc.contains("bold") {
            5
        } else if entry_lc.contains("semibold") {
            3
        } else if entry_lc.contains("black") {
            7
        } else {
            1
        }
    } else if entry_lc.contains("semibold") {
        2
    } else if entry_lc.contains("extrabold") || entry_lc.contains("ultrabold") {
        9
    } else if entry_lc.contains("bold") {
        4
    } else if entry_lc.contains("black") {
        6
    } else if entry_lc.contains("medium") {
        8
    } else {
        10
    }
}

#[cfg(all(feature = "software", windows))]
fn is_style_remainder(rest: &str) -> bool {
    const TOKENS: &[&str] = &[
        "regular",
        "italic",
        "oblique",
        "bold",
        "semibold",
        "demibold",
        "extrabold",
        "ultrabold",
        "extralight",
        "ultralight",
        "light",
        "medium",
        "black",
        "heavy",
        "thin",
        "normal",
        "book",
        "roman",
        "slanted",
    ];
    let mut rem = rest;
    while !rem.is_empty() {
        let mut matched = false;
        for tok in TOKENS {
            if let Some(after) = rem.strip_prefix(tok) {
                rem = after;
                matched = true;
                break;
            }
        }
        if !matched {
            return false;
        }
    }
    true
}

#[cfg(all(feature = "software", windows))]
fn registry_value_matches(entry_name: &str, file_stem: &str, target_lc: &str) -> bool {
    let target_key = compact_alnum(target_lc);
    if target_key.is_empty() {
        return false;
    }
    let cleaned = strip_font_registry_suffix(entry_name).to_ascii_lowercase();
    for part in cleaned.split('&') {
        let p = part.trim();
        if p == target_lc {
            return true;
        }
        if let Some(rest) = p.strip_prefix(target_lc)
            && (rest.starts_with(' ') || rest.starts_with('-'))
        {
            return true;
        }
        let pk = compact_alnum(p);
        if pk == target_key {
            return true;
        }
        if let Some(rest) = pk.strip_prefix(&target_key)
            && is_style_remainder(rest)
        {
            return true;
        }
    }
    let sk = compact_alnum(file_stem);
    if sk == target_key {
        return true;
    }
    if let Some(rest) = sk.strip_prefix(&target_key)
        && is_style_remainder(rest)
    {
        return true;
    }
    false
}

#[cfg(all(feature = "software", windows))]
fn collect_registry_font_paths(
    hkey: windows::Win32::System::Registry::HKEY,
    default_dir: &std::path::Path,
    target_lc: &str,
    out: &mut Vec<(u8, std::path::PathBuf)>,
) {
    use windows::Win32::Foundation::ERROR_SUCCESS;
    use windows::Win32::System::Registry::{
        HKEY, KEY_READ, REG_SZ, RegCloseKey, RegEnumValueW, RegOpenKeyExW,
    };
    use windows::core::PCWSTR;

    let subkey: Vec<u16> = "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\Fonts\0"
        .encode_utf16()
        .collect();
    let mut handle = HKEY::default();
    let status =
        unsafe { RegOpenKeyExW(hkey, PCWSTR(subkey.as_ptr()), None, KEY_READ, &mut handle) };
    if status != ERROR_SUCCESS {
        return;
    }

    let mut name_buf = vec![0u16; 512];
    let mut data_buf = vec![0u8; 1024];
    let mut idx = 0u32;
    loop {
        let mut name_len = name_buf.len() as u32;
        let mut data_len = data_buf.len() as u32;
        let mut val_type = 0u32;
        let res = unsafe {
            RegEnumValueW(
                handle,
                idx,
                Some(windows::core::PWSTR(name_buf.as_mut_ptr())),
                &mut name_len,
                None,
                Some(&mut val_type),
                Some(data_buf.as_mut_ptr()),
                Some(&mut data_len),
            )
        };
        idx += 1;
        if res != ERROR_SUCCESS {
            break;
        }
        if val_type != REG_SZ.0 {
            continue;
        }
        let u16_len = (data_len as usize) / 2;
        let mut words = Vec::with_capacity(u16_len);
        for chunk in data_buf[..u16_len * 2].chunks_exact(2) {
            let w = u16::from_le_bytes([chunk[0], chunk[1]]);
            if w == 0 {
                break;
            }
            words.push(w);
        }
        let raw_path = String::from_utf16_lossy(&words);
        let trimmed = raw_path.trim();
        if trimmed.is_empty() {
            continue;
        }
        let p = std::path::PathBuf::from(trimmed);
        let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("");
        let name = String::from_utf16_lossy(&name_buf[..name_len as usize]);
        if !registry_value_matches(&name, stem, target_lc) {
            continue;
        }
        let resolved = if p.is_absolute() {
            p
        } else {
            default_dir.join(p)
        };
        if resolved.is_file() && !out.iter().any(|(_, existing)| existing == &resolved) {
            let prio = weight_priority(&compact_alnum(strip_font_registry_suffix(&name)));
            out.push((prio, resolved));
        }
    }
    unsafe {
        let _ = RegCloseKey(handle);
    }
}

#[cfg(all(feature = "software", windows))]
fn load_windows_font_family(db: &mut cosmic_text::fontdb::Database, family_lc: &str) {
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};

    let sys_dir = std::path::PathBuf::from(r"C:\Windows\Fonts");
    let user_dir = std::env::var_os("LOCALAPPDATA")
        .map(|d| std::path::PathBuf::from(d).join(r"Microsoft\Windows\Fonts"));

    let mut paths = Vec::new();
    let mut query = Some(family_lc);
    while let Some(target) = query {
        collect_registry_font_paths(HKEY_LOCAL_MACHINE, &sys_dir, target, &mut paths);
        if let Some(ref ud) = user_dir {
            collect_registry_font_paths(HKEY_CURRENT_USER, ud, target, &mut paths);
        }
        if !paths.is_empty() {
            break;
        }
        query = strip_weight_suffix(target);
    }
    paths.sort_by_key(|(prio, _)| *prio);
    for (_, path) in paths.into_iter().take(8) {
        let _ = db.load_font_file(path);
    }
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
