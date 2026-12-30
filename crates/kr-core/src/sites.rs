//! Browser site detection and filtering.
//!
//! Filters media reported by browsers based on `sites_off` (blocked known sites)
//! and `sites_other` (whether unknown/unrecognized sites are allowed).

use std::collections::{BTreeSet, HashMap};

pub const OTHER: &str = "other";

pub const SITES: &[(&str, &str)] = &[
    ("ytmusic", "YouTube Music"),
    ("youtube", "YouTube"),
    ("spotify", "Spotify"),
    ("soundcloud", "SoundCloud"),
    ("applemusic", "Apple Music"),
    ("deezer", "Deezer"),
    ("tidal", "Tidal"),
    ("amazon", "Amazon Music"),
    ("qobuz", "Qobuz"),
    ("bandcamp", "Bandcamp"),
    ("audiomack", "Audiomack"),
    ("napster", "Napster"),
    ("pandora", "Pandora"),
    ("jiosaavn", "JioSaavn"),
];

const DOMAINS: &[(&str, &str)] = &[
    ("ytmusic", "music.youtube.com"),
    ("youtube", "youtube.com"),
    ("spotify", "spotify.com"),
    ("soundcloud", "soundcloud.com"),
    ("applemusic", "music.apple.com"),
    ("deezer", "deezer.com"),
    ("tidal", "tidal.com"),
    ("amazon", "music.amazon."),
    ("qobuz", "qobuz.com"),
    ("bandcamp", "bandcamp.com"),
    ("audiomack", "audiomack.com"),
    ("napster", "napster.com"),
    ("pandora", "pandora.com"),
    ("jiosaavn", "jiosaavn.com"),
];

const BROWSERS: &[&str] = &[
    "operagx",
    "opera",
    "chrome",
    "msedge",
    "firefox",
    "brave",
    "vivaldi",
    "thebrowsercompany",
    "chromium",
    "librewolf",
    "waterfox",
    "floorp",
    "zen.exe",
    "yandex",
    "duckduckgo",
    "thorium",
    "helium",
];

fn is_hex16(s: &str) -> bool {
    s.len() == 16 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

pub fn is_browser(app_id: &str) -> bool {
    let low = app_id.trim().to_ascii_lowercase();
    if low.is_empty() {
        return false;
    }
    if is_hex16(&low) {
        return true;
    }
    BROWSERS.iter().any(|needle| low.contains(needle))
}

fn is_host_like(s: &str) -> bool {
    if s.is_empty() || !s.contains('.') {
        return false;
    }
    let parts: Vec<&str> = s.split('.').collect();
    if parts.len() < 2 {
        return false;
    }
    let Some(tld) = parts.last() else {
        return false;
    };
    if tld.len() < 2 || !tld.bytes().all(|b| b.is_ascii_lowercase()) {
        return false;
    }
    parts.iter().all(|part| {
        !part.is_empty()
            && part
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    })
}

pub fn site_of_host(artist: &str) -> Option<&'static str> {
    let host = artist.trim().to_ascii_lowercase();
    if !is_host_like(&host) {
        return None;
    }
    for (sid, dom) in DOMAINS {
        if host == *dom
            || host.ends_with(&format!(".{dom}"))
            || (dom.ends_with('.') && (host.starts_with(dom) || host.contains(&format!(".{dom}"))))
        {
            return Some(sid);
        }
    }
    Some(OTHER)
}

fn fold(s: &str) -> String {
    s.replace('\u{200b}', "")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

pub fn site_of_text(text: &str) -> Option<&'static str> {
    let low = text.to_lowercase();
    if low.contains("youtube music") || low.contains("youtubemusic") {
        return Some("ytmusic");
    }
    let checks: &[(&str, &str)] = &[
        ("youtube", "youtube"),
        ("spotify", "spotify"),
        ("soundcloud", "soundcloud"),
        ("applemusic", "apple music"),
        ("deezer", "deezer"),
        ("tidal", "tidal"),
        ("amazon", "amazon music"),
        ("qobuz", "qobuz"),
        ("bandcamp", "bandcamp"),
        ("audiomack", "audiomack"),
        ("napster", "napster"),
        ("pandora", "pandora"),
        ("jiosaavn", "jiosaavn"),
    ];
    for (sid, needle) in checks {
        if low.contains(needle) {
            return Some(sid);
        }
    }
    None
}

pub struct SiteGuard {
    pub off: BTreeSet<String>,
    pub other: bool,
    last: HashMap<String, String>,
    pub seen: HashMap<String, (String, bool)>,
}

impl SiteGuard {
    pub fn new(off: impl IntoIterator<Item = String>, other: bool) -> Self {
        Self {
            off: off.into_iter().collect(),
            other,
            last: HashMap::new(),
            seen: HashMap::new(),
        }
    }

    pub fn update(&mut self, off: impl IntoIterator<Item = String>, other: bool) {
        self.off = off.into_iter().collect();
        self.other = other;
    }

    pub fn site(
        &mut self,
        app_id: &str,
        title: &str,
        artist: &str,
        tab_titles: &[String],
    ) -> Option<String> {
        if !is_browser(app_id) {
            return None;
        }
        let host = site_of_host(artist);
        if let Some(h) = host
            && h != OTHER
        {
            self.last.insert(app_id.to_owned(), h.to_owned());
            return Some(h.to_owned());
        }
        let effective_artist = if host == Some(OTHER) { "" } else { artist };
        let t = fold(title);
        let a = fold(effective_artist);

        if t.chars().count() >= 2 {
            for tab in tab_titles {
                let tab_fold = fold(tab);
                if let Some(sid) = site_of_text(tab)
                    && tab_fold.contains(&t)
                {
                    self.last.insert(app_id.to_owned(), sid.to_owned());
                    return Some(sid.to_owned());
                }
            }
        }
        if a.is_empty() {
            return Some(OTHER.to_owned());
        }
        let first_artist = a.split(',').next().unwrap_or("").trim();
        for tab in tab_titles {
            let tab_fold = fold(tab);
            if site_of_text(tab).is_none()
                && !t.is_empty()
                && tab_fold.contains(&t)
                && !first_artist.is_empty()
                && tab_fold.contains(first_artist)
                && (tab.contains(" • ") || tab.contains(" · "))
            {
                self.last.insert(app_id.to_owned(), "spotify".to_owned());
                return Some("spotify".to_owned());
            }
        }
        if let Some(prev) = self.last.get(app_id) {
            return Some(prev.clone());
        }
        for tab in tab_titles {
            if let Some(sid) = site_of_text(tab)
                && sid != "youtube"
            {
                return Some(sid.to_owned());
            }
        }
        if host.is_none() && tab_titles.is_empty() {
            return None;
        }
        Some(OTHER.to_owned())
    }

    pub fn enabled(&self, sid: &str) -> bool {
        if sid == OTHER {
            self.other
        } else {
            !self.off.contains(sid)
        }
    }

    pub fn allows(
        &mut self,
        app_id: &str,
        title: &str,
        artist: &str,
        tab_titles: &[String],
    ) -> (bool, String) {
        let Some(sid) = self.site(app_id, title, artist, tab_titles) else {
            return (true, String::new());
        };
        let ok = self.enabled(&sid);
        self.seen.insert(app_id.to_owned(), (sid.clone(), ok));
        (ok, sid)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_hosts_and_browsers() {
        assert!(is_browser("chrome.exe"));
        assert!(is_browser("msedge"));
        assert!(is_browser("308046B0AF4A39CB")); // Firefox AUMID
        assert!(!is_browser("Spotify.exe"));

        assert_eq!(site_of_host("music.youtube.com"), Some("ytmusic"));
        assert_eq!(site_of_host("open.spotify.com"), Some("spotify"));
        assert_eq!(site_of_host("music.amazon.fr"), Some("amazon"));
        assert_eq!(site_of_host("evilmusic.amazon.com"), Some(OTHER));
        assert_eq!(site_of_host("example.org"), Some(OTHER));
        assert_eq!(site_of_host("Ado"), None);
    }

    #[test]
    fn filters_blocked_and_other_sites() {
        let mut guard = SiteGuard::new(["youtube".to_owned()], false);
        assert_eq!(
            guard.allows("Spotify.exe", "Song", "Artist", &[]),
            (true, String::new())
        );
        assert_eq!(
            guard.allows("chrome.exe", "Song", "music.youtube.com", &[]),
            (true, "ytmusic".to_owned())
        );
        assert_eq!(
            guard.allows("chrome.exe", "Video", "youtube.com", &[]),
            (false, "youtube".to_owned())
        );
        assert_eq!(
            guard.allows("msedge.exe", "Clip", "unknown.example", &[]),
            (false, OTHER.to_owned())
        );
        guard.update(Vec::new(), true);
        assert_eq!(
            guard.allows("msedge.exe", "Clip", "unknown.example", &[]),
            (true, OTHER.to_owned())
        );
    }
}
