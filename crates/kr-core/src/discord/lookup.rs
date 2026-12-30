use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant};

const NEGATIVE_CACHE_TTL: Duration = Duration::from_secs(300);

use serde_json::Value;

use super::{
    COVER_CACHE_MAX, COVER_TIMEOUT_SECS, COVER_USER_AGENT, DEEZER_SEARCH_URL, ITUNES_SEARCH_URL,
    ODESLI_LINKS_URL, TrackMeta, TrackQuery, has_cjk, normalize_name, primary_artist,
    score_candidate, strip_title_annotations,
};

#[derive(Debug, Clone, Default)]
struct PlatformLinks {
    spotify_url: Option<String>,
    ytmusic_url: Option<String>,
    youtube_url: Option<String>,
}

pub struct CoverLookup {
    agent: ureq::Agent,
    cache: HashMap<String, (Instant, Option<TrackMeta>)>,
    order: VecDeque<String>,
    links_cache: HashMap<String, (Instant, Option<PlatformLinks>)>,
    links_order: VecDeque<String>,
}

impl Default for CoverLookup {
    fn default() -> Self {
        Self::new()
    }
}

impl CoverLookup {
    pub fn new() -> Self {
        let agent = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(COVER_TIMEOUT_SECS)))
            .http_status_as_error(false)
            .build()
            .into();
        Self {
            agent,
            cache: HashMap::new(),
            order: VecDeque::new(),
            links_cache: HashMap::new(),
            links_order: VecDeque::new(),
        }
    }

    pub fn lookup(
        &mut self,
        title: &str,
        artist: &str,
        album: &str,
        duration_secs: f64,
    ) -> Option<TrackMeta> {
        let song = strip_title_annotations(title);
        if song.is_empty() {
            return None;
        }
        let singer = primary_artist(artist);
        let key = format!(
            "{}|{}|{}",
            normalize_name(&song),
            normalize_name(&singer),
            normalize_name(album)
        );
        if let Some((at, cached)) = self.cache.get(&key)
            && (cached.is_some() || at.elapsed() < NEGATIVE_CACHE_TTL)
        {
            return cached.clone();
        }
        let use_jp = has_cjk(title) || has_cjk(artist) || has_cjk(album);
        let mut best = self
            .query_deezer(&song, &singer, album, duration_secs)
            .into_iter()
            .chain(self.query_itunes(&song, &singer, album, duration_secs, None))
            .max_by_key(|(score, _)| *score);

        if use_jp && best.as_ref().is_none_or(|(s, _)| *s < 110) {
            let jp = self.query_itunes(&song, &singer, album, duration_secs, Some("JP"));
            if let Some((jp_score, jp_meta)) = jp
                && best.as_ref().is_none_or(|(s, _)| jp_score >= *s)
            {
                best = Some((jp_score, jp_meta));
            }
        }
        let found = best.map(|(_, m)| m);
        if self.order.len() >= COVER_CACHE_MAX
            && !self.cache.contains_key(&key)
            && let Some(oldest) = self.order.pop_front()
        {
            self.cache.remove(&oldest);
        }
        self.order.retain(|k| k != &key);
        self.order.push_back(key.clone());
        self.cache.insert(key, (Instant::now(), found.clone()));
        found
    }

    pub fn resolve_platform_links(&mut self, meta: &mut TrackMeta) {
        let Some(source_url) = meta.track_url.clone() else {
            return;
        };
        if !source_url.starts_with("https://") {
            return;
        }
        let resolved = if let Some((at, cached)) = self.links_cache.get(&source_url)
            && (cached.is_some() || at.elapsed() < NEGATIVE_CACHE_TTL)
        {
            cached.clone()
        } else {
            let api_url = format!(
                "{ODESLI_LINKS_URL}?url={}",
                urlencoding::encode(&source_url)
            );
            let fetched = self.get_json(&api_url).and_then(|data| {
                let platforms = data.get("linksByPlatform")?;
                let extract = |key: &str| {
                    platforms
                        .get(key)
                        .and_then(|v| v.get("url"))
                        .and_then(Value::as_str)
                        .filter(|u| u.starts_with("https://"))
                        .map(str::to_owned)
                };
                let links = PlatformLinks {
                    spotify_url: extract("spotify"),
                    ytmusic_url: extract("youtubeMusic"),
                    youtube_url: extract("youtube"),
                };
                (links.spotify_url.is_some()
                    || links.ytmusic_url.is_some()
                    || links.youtube_url.is_some())
                .then_some(links)
            });
            if self.links_order.len() >= COVER_CACHE_MAX
                && !self.links_cache.contains_key(&source_url)
                && let Some(oldest) = self.links_order.pop_front()
            {
                self.links_cache.remove(&oldest);
            }
            self.links_order.retain(|k| k != &source_url);
            self.links_order.push_back(source_url.clone());
            self.links_cache
                .insert(source_url, (Instant::now(), fetched.clone()));
            fetched
        };
        if let Some(links) = resolved {
            meta.spotify_url = links.spotify_url;
            meta.ytmusic_url = links.ytmusic_url;
            meta.youtube_url = links.youtube_url;
        }
    }

    fn get_json(&self, url: &str) -> Option<Value> {
        let mut resp = self
            .agent
            .get(url)
            .header("User-Agent", COVER_USER_AGENT)
            .call()
            .ok()?;
        if !(200..300).contains(&resp.status().as_u16()) {
            return None;
        }
        resp.body_mut().read_json::<Value>().ok()
    }

    fn query_deezer(
        &self,
        song: &str,
        singer: &str,
        album: &str,
        duration_secs: f64,
    ) -> Option<(i32, TrackMeta)> {
        let q = format!("{singer} {song}").trim().to_owned();
        let url = format!("{DEEZER_SEARCH_URL}?q={}&limit=8", urlencoding::encode(&q));
        let data = self.get_json(&url)?;
        let mut best: Option<(i32, TrackMeta)> = None;
        for item in data.get("data")?.as_array()? {
            let item_title = item.get("title").and_then(Value::as_str).unwrap_or("");
            let item_artist = item
                .pointer("/artist/name")
                .and_then(Value::as_str)
                .unwrap_or("");
            let item_album = item
                .pointer("/album/title")
                .and_then(Value::as_str)
                .unwrap_or("");
            let cand_dur = item
                .get("duration")
                .and_then(Value::as_f64)
                .filter(|d| *d > 0.0);
            let score = score_candidate(
                &TrackQuery {
                    song,
                    singer,
                    album,
                    duration_secs,
                },
                item_title,
                item_artist,
                item_album,
                cand_dur,
            );
            if score == 0 {
                continue;
            }
            let cover_url = item
                .pointer("/album/cover_big")
                .or_else(|| item.pointer("/album/cover_xl"))
                .and_then(Value::as_str)
                .filter(|u| u.starts_with("https://"))
                .map(str::to_owned);
            let track_url = item
                .get("link")
                .and_then(Value::as_str)
                .filter(|u| u.starts_with("https://"))
                .map(str::to_owned);
            if (cover_url.is_some() || track_url.is_some() || cand_dur.is_some())
                && best.as_ref().is_none_or(|(s, _)| score > *s)
            {
                best = Some((
                    score,
                    TrackMeta {
                        cover_url,
                        track_url,
                        track_source: Some("Deezer"),
                        duration_secs: cand_dur,
                        ..Default::default()
                    },
                ));
            }
        }
        best
    }

    fn query_itunes(
        &self,
        song: &str,
        singer: &str,
        album: &str,
        duration_secs: f64,
        country: Option<&str>,
    ) -> Option<(i32, TrackMeta)> {
        let term = format!("{singer} {song}").trim().to_owned();
        let country_param = country.map(|c| format!("&country={c}")).unwrap_or_default();
        let url = format!(
            "{ITUNES_SEARCH_URL}?term={}&media=music&entity=song&limit=8{country_param}",
            urlencoding::encode(&term)
        );
        let data = self.get_json(&url)?;
        let mut best: Option<(i32, TrackMeta)> = None;
        for item in data.get("results")?.as_array()? {
            let item_title = item.get("trackName").and_then(Value::as_str).unwrap_or("");
            let item_artist = item.get("artistName").and_then(Value::as_str).unwrap_or("");
            let item_album = item
                .get("collectionName")
                .and_then(Value::as_str)
                .unwrap_or("");
            let cand_dur = item
                .get("trackTimeMillis")
                .and_then(Value::as_f64)
                .map(|ms| ms / 1000.0)
                .filter(|d| *d > 0.0);
            let score = score_candidate(
                &TrackQuery {
                    song,
                    singer,
                    album,
                    duration_secs,
                },
                item_title,
                item_artist,
                item_album,
                cand_dur,
            );
            if score == 0 {
                continue;
            }
            let cover_url = item
                .get("artworkUrl100")
                .and_then(Value::as_str)
                .filter(|u| u.starts_with("https://"))
                .map(|u| u.replace("100x100bb", "512x512bb"));
            let track_url = item
                .get("trackViewUrl")
                .and_then(Value::as_str)
                .filter(|u| u.starts_with("https://"))
                .map(str::to_owned);
            if (cover_url.is_some() || track_url.is_some() || cand_dur.is_some())
                && best.as_ref().is_none_or(|(s, _)| score > *s)
            {
                best = Some((
                    score,
                    TrackMeta {
                        cover_url,
                        track_url,
                        track_source: Some("Apple Music"),
                        duration_secs: cand_dur,
                        ..Default::default()
                    },
                ));
            }
        }
        best
    }
}
