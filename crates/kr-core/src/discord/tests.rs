use serde_json::json;

use super::*;
use crate::config::{DEFAULT_DISCORD_SMALL_ICON_URL, DiscordSettings};

#[test]
fn validates_client_ids() {
    assert!(is_valid_client_id("1585628312523243614"));
    assert!(is_valid_client_id("1234567890123456"));
    assert!(!is_valid_client_id(""));
    assert!(!is_valid_client_id("12345"));
    assert!(!is_valid_client_id("158562831252324361a"));
}

#[test]
fn encodes_and_decodes_ipc_frames() {
    let payload = json!({ "v": 1, "client_id": "1585628312523243614" });
    let frame = encode_frame(OP_HANDSHAKE, &payload).expect("encode");
    let header: [u8; 8] = frame[..8].try_into().expect("header");
    let (op, len) = decode_header(header).expect("decode");
    assert_eq!(op, OP_HANDSHAKE);
    assert_eq!(len, frame.len() - 8);
    let parsed: Value = serde_json::from_slice(&frame[8..]).expect("json");
    assert_eq!(parsed, payload);
}

#[test]
fn rejects_oversized_ipc_frame_headers() {
    let mut header = [0u8; 8];
    header[..4].copy_from_slice(&OP_FRAME.to_le_bytes());
    header[4..8].copy_from_slice(&((MAX_FRAME_BYTES + 1) as u32).to_le_bytes());
    assert!(decode_header(header).is_err());
}

#[test]
fn clips_multibyte_unicode_safely() {
    assert_eq!(clip_text("a"), None);
    assert_eq!(
        clip_text("  Hello   World  ").as_deref(),
        Some("Hello World")
    );
    let long_jp = "夜".repeat(200);
    let clipped = clip_text(&long_jp).expect("clipped");
    assert_eq!(clipped.chars().count(), TEXT_MAX_CHARS);
    assert!(clipped.ends_with("..."));
}

#[test]
fn builds_and_deduplicates_activity_with_drift_tolerance() {
    let cfg = DiscordSettings {
        enabled: true,
        ..Default::default()
    };
    let t1 = PresenceTrack {
        title: "Blue Bird".to_owned(),
        artist: "Ikimonogakari".to_owned(),
        album: "My Song Your Song".to_owned(),
        duration_secs: 215.0,
        position_secs: 30.0,
        playing: true,
        observed_at_ms: 1_700_000_030_000,
        app_id: "Spotify.exe".to_owned(),
        site: String::new(),
    };
    let meta = TrackMeta {
        cover_url: Some("https://cdn.example.com/a.jpg".to_owned()),
        track_url: Some("https://www.deezer.com/track/42".to_owned()),
        track_source: Some("Deezer"),
        duration_secs: Some(215.0),
        spotify_url: Some("https://open.spotify.com/track/abc123".to_owned()),
        ytmusic_url: Some("https://music.youtube.com/watch?v=xyz".to_owned()),
        youtube_url: Some("https://www.youtube.com/watch?v=xyz".to_owned()),
    };
    let mut t2 = t1.clone();
    t2.observed_at_ms += 1_500;

    let a1 = build_activity(Some(&t1), Some(&meta), &cfg);
    let a2 = build_activity(Some(&t2), Some(&meta), &cfg);
    assert!(same_activity(a1.as_ref(), a2.as_ref()));

    let buttons = a1
        .as_ref()
        .and_then(|v| v.get("buttons"))
        .and_then(Value::as_array)
        .expect("buttons");
    assert_eq!(buttons.len(), 2);
    assert_eq!(buttons[0]["label"], "Listen on Spotify");
    assert_eq!(buttons[0]["url"], "https://open.spotify.com/track/abc123");
    assert_eq!(buttons[1]["label"], "Kashi Rhythm");

    let mut t3 = t1.clone();
    t3.observed_at_ms += 5_000;
    let a3 = build_activity(Some(&t3), Some(&meta), &cfg);
    assert!(!same_activity(a1.as_ref(), a3.as_ref()));

    let mut no_dur = t1.clone();
    no_dur.duration_secs = 0.0;
    no_dur.app_id = "chrome.exe".to_owned();
    let fallback_act = build_activity(Some(&no_dur), Some(&meta), &cfg).expect("fallback");
    assert!(fallback_act.pointer("/timestamps/end").is_some());
    assert_eq!(fallback_act["buttons"][0]["label"], "Listen on Deezer");
    assert_eq!(
        fallback_act["buttons"][0]["url"],
        "https://www.deezer.com/track/42"
    );

    let mut paused = t1;
    paused.playing = false;
    assert!(build_activity(Some(&paused), None, &cfg).is_none());

    let mut keep_paused = cfg;
    keep_paused.clear_on_pause = false;
    let paused_act = build_activity(Some(&paused), None, &keep_paused).expect("kept");
    assert!(paused_act.get("timestamps").is_none());
    assert_eq!(
        paused_act["assets"]["small_image"],
        DEFAULT_DISCORD_SMALL_ICON_URL
    );

    let mut yt = paused.clone();
    yt.playing = true;
    yt.site = "youtube".to_owned();
    let mut hidden_cfg = keep_paused;
    hidden_cfg.hidden_sites = vec!["youtube".to_owned()];
    assert!(build_activity(Some(&yt), None, &hidden_cfg).is_none());
}

#[test]
fn scores_mixed_cjk_and_romaji_candidates() {
    let query = TrackQuery {
        song: "はつこい",
        singer: "Nakanoke no Itsutsugo",
        album: "TVアニメ「五等分の花嫁」5th Anniversary Best Album",
        duration_secs: 314.5,
    };
    let exact_album = score_candidate(
        &query,
        "はつこい",
        "中野家の五つ子",
        "TVアニメ「五等分の花嫁」5th Anniversary Best Album",
        Some(314.45),
    );
    let ep_match = score_candidate(
        &query,
        "Hatsukoi",
        "中野家の五つ子",
        "Gotobun no Katachi / Hatsukoi - EP",
        Some(314.53),
    );
    let wrong_song = score_candidate(
        &query,
        "Other Song",
        "Someone Else",
        "Other Album",
        Some(190.0),
    );
    assert!(exact_album > ep_match);
    assert!(ep_match > 0);
    assert_eq!(wrong_song, 0);
}
