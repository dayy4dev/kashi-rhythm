use super::*;

#[test]
fn parses_lrc_multi_timestamp_and_skips_credits() {
    let lrc = "[00:05.00]Lyrics by: Someone\n[00:10.50][01:02.00]Hello <00:10.80>world\n";
    let lines = parse_lrc(lrc);
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0].text, "Hello world");
    assert!((lines[0].time_secs - 10.5).abs() < 0.001);
    assert!((lines[1].time_secs - 62.0).abs() < 0.001);
}

#[test]
fn parses_yrc_word_timings() {
    let yrc = "[1000,2000](1000,500,0)Hel(1500,500,0)lo (2000,1000,0)world\n";
    let lines = parse_yrc(yrc);
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].text, "Hello world");
    assert_eq!(lines[0].chars.as_ref().unwrap().len(), 11);
}

#[test]
fn cleans_title_and_splits_adlibs() {
    assert_eq!(
        clean_title("Song Name (Official Video) feat. Guest"),
        "Song Name"
    );
    let split = split_adlibs(vec![Line::new(1.0, "I love you (yeah)")]);
    assert_eq!(split[0].text, "I love you");
    assert_eq!(split[0].adlib, "yeah");
}

#[test]
fn restores_masked_words_from_reference() {
    let mut masked = vec![Line::new(10.0, "What the f*** now")];
    let reference = vec![Line::new(10.2, "What the fuck now")];
    restore_masked(&mut masked, &reference);
    assert_eq!(masked[0].text, "What the fuck now");
}

#[test]
fn extracts_singers_and_adds_pauses() {
    let lines = extract_singers(
        vec![
            Line::new(1.0, "[Verse 1]"),
            Line::new(2.0, "Alice: Hello there"),
            Line::new(4.0, "Bob: Hi back"),
            Line::new(6.0, "Alice: Nice"),
        ],
        "Alice",
    );
    assert_eq!(lines.len(), 3);
    assert_eq!(lines[0].singer, "Alice");
    assert_eq!(lines[0].text, "Hello there");

    let mut a = Line::new(1.0, "Start");
    a.end_secs = Some(2.0);
    let b = Line::new(9.0, "After pause");
    let paused = add_pauses(vec![a, b], 4.0);
    assert_eq!(paused.len(), 3);
    assert!(paused[1].text.is_empty());
}

#[test]
fn strips_inline_han_translations_from_latin_songs_only() {
    let cupid = vec![
        Line::new(1.0, "A hopeless romantic all my life我一生都是浪漫主义者"),
        Line::new(4.0, "Cupid is so dumb丘比特一点也不靠谱"),
        Line::new(4.5, "You'll find lovers like you and me 像我们这样的伴侣"),
        Line::new(5.0, "寂寞"),
        Line::new(6.0, "Oh why, oh why?"),
    ];
    let cleaned = strip_inline_cjk_translations(cupid);
    assert_eq!(cleaned.len(), 4);
    assert_eq!(cleaned[0].text, "A hopeless romantic all my life");
    assert_eq!(cleaned[1].text, "Cupid is so dumb");
    assert_eq!(cleaned[2].text, "You'll find lovers like you and me");
    assert_eq!(cleaned[3].text, "Oh why, oh why?");

    let jpop = vec![
        Line::new(1.0, "Hello world"),
        Line::new(2.0, "Jump higher now"),
        Line::new(3.0, "君の名前だよ"),
    ];
    assert_eq!(strip_inline_cjk_translations(jpop.clone()), jpop);

    let kpop = vec![
        Line::new(1.0, "I love you"),
        Line::new(2.0, "Hold me close"),
        Line::new(3.0, "사랑해"),
    ];
    assert_eq!(strip_inline_cjk_translations(kpop.clone()), kpop);
}
