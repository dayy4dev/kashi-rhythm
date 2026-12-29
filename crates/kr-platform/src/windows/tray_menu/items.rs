use windows::Win32::Foundation::RECT;

use crate::traits::TrayAction;

const MENU_HEADER: usize = 1000;
const MENU_UPDATE: usize = 1009;
const MENU_TOGGLE: usize = 1001;
const MENU_SYNC_PAUSE: usize = 1007;
const MENU_COPY_LYRIC: usize = 1008;
const MENU_SCREENSAVER: usize = 1006;
const MENU_PREVIEW_NOTCH: usize = 1002;
const MENU_AUTO_START: usize = 1003;
const MENU_SETTINGS: usize = 1004;
const MENU_QUIT: usize = 1005;

#[derive(Clone, Copy)]
pub(super) enum TrayIcon {
    None,
    Update,
    Eye,
    Pause,
    Copy,
    Disc,
    Notch,
    Power,
    Gear,
    Quit,
}

#[derive(Clone)]
pub(super) struct MenuItemSpec {
    pub id: usize,
    pub icon: TrayIcon,
    pub label: String,
    pub shortcut: String,
    pub subtext: String,
    pub update_tag: String,
    pub checked: bool,
    pub has_switch: bool,
    pub active_icon: bool,
    pub is_header: bool,
    pub is_update: bool,
    pub is_danger: bool,
    pub sep_before: bool,
}

impl MenuItemSpec {
    fn base(id: usize, icon: TrayIcon, label: impl Into<String>) -> Self {
        Self {
            id,
            icon,
            label: label.into(),
            shortcut: String::new(),
            subtext: String::new(),
            update_tag: String::new(),
            checked: false,
            has_switch: false,
            active_icon: false,
            is_header: false,
            is_update: false,
            is_danger: false,
            sep_before: false,
        }
    }
}

pub(super) fn build_items(
    overlay_visible: bool,
    screensaver_open: bool,
    sync_paused: bool,
    auto_start_on: bool,
    track_title: String,
    track_artist: String,
    update_tag: Option<String>,
) -> Vec<MenuItemSpec> {
    let header_title = if track_title.trim().is_empty() {
        "Kashi Rhythm".to_owned()
    } else {
        track_title
    };
    let header_sub = if track_artist.trim().is_empty() {
        if header_title == "Kashi Rhythm" {
            "Idle".to_owned()
        } else {
            "Now playing".to_owned()
        }
    } else {
        track_artist
    };

    let mut header = MenuItemSpec::base(MENU_HEADER, TrayIcon::None, header_title);
    header.subtext = header_sub;
    header.is_header = true;
    let mut items = vec![header];

    if let Some(tag) = update_tag {
        let mut upd = MenuItemSpec::base(MENU_UPDATE, TrayIcon::Update, "Update available");
        upd.update_tag = tag;
        upd.is_update = true;
        items.push(upd);
    }

    let mut toggle = MenuItemSpec::base(MENU_TOGGLE, TrayIcon::Eye, "Show Lyrics");
    toggle.shortcut = "Ctrl+Alt+L".to_owned();
    toggle.checked = overlay_visible;
    toggle.has_switch = true;
    toggle.active_icon = overlay_visible;

    let mut sync = MenuItemSpec::base(
        MENU_SYNC_PAUSE,
        TrayIcon::Pause,
        if sync_paused {
            "Lyric sync paused"
        } else {
            "Pause Lyric Sync"
        },
    );
    sync.checked = sync_paused;
    sync.has_switch = true;
    sync.active_icon = sync_paused;

    let copy = MenuItemSpec::base(MENU_COPY_LYRIC, TrayIcon::Copy, "Copy Lyric Line");

    let mut ss = MenuItemSpec::base(
        MENU_SCREENSAVER,
        TrayIcon::Disc,
        if screensaver_open {
            "Close Screen Saver"
        } else {
            "Open Screen Saver"
        },
    );
    ss.shortcut = "Ctrl+Alt+K".to_owned();
    ss.checked = screensaver_open;
    ss.active_icon = screensaver_open;
    ss.sep_before = true;

    let notch = MenuItemSpec::base(MENU_PREVIEW_NOTCH, TrayIcon::Notch, "Preview Notch");

    let mut auto_start = MenuItemSpec::base(MENU_AUTO_START, TrayIcon::Power, "Run on Startup");
    auto_start.checked = auto_start_on;
    auto_start.has_switch = true;
    auto_start.active_icon = auto_start_on;
    auto_start.sep_before = true;

    let settings = MenuItemSpec::base(MENU_SETTINGS, TrayIcon::Gear, "Settings...");

    let mut quit = MenuItemSpec::base(MENU_QUIT, TrayIcon::Quit, "Quit Kashi Rhythm");
    quit.is_danger = true;
    quit.sep_before = true;

    items.extend([toggle, sync, copy, ss, notch, auto_start, settings, quit]);
    items
}

pub(super) fn compute_layout(items: &[MenuItemSpec], scale: f32) -> (i32, i32, Vec<RECT>) {
    let width = (288.0 * scale).round() as i32;
    let pad = (8.0 * scale).round() as i32;
    let sep_gap = (13.0 * scale).round() as i32;
    let row_gap = (1.0 * scale).round() as i32;
    let mut y = pad;
    let mut rects = Vec::with_capacity(items.len());
    for (idx, item) in items.iter().enumerate() {
        if item.sep_before {
            y += sep_gap;
        } else if idx > 0 {
            let prev = &items[idx - 1];
            if prev.is_header || prev.is_update {
                y += (6.0 * scale).round() as i32;
            } else {
                y += row_gap;
            }
        }
        let h = if item.is_header {
            (70.0 * scale).round() as i32
        } else if item.is_update {
            (32.0 * scale).round() as i32
        } else {
            (34.0 * scale).round() as i32
        };
        rects.push(RECT {
            left: pad,
            top: y,
            right: width - pad,
            bottom: y + h,
        });
        y += h;
    }
    (width, y + pad, rects)
}

pub(super) fn flip_toggle_item(item: &mut MenuItemSpec) {
    item.checked = !item.checked;
    item.active_icon = item.checked;
    if item.id == MENU_SYNC_PAUSE {
        item.label = if item.checked {
            "Lyric sync paused".to_owned()
        } else {
            "Pause Lyric Sync".to_owned()
        };
    }
}

pub(super) fn action_for_id(id: usize) -> Option<TrayAction> {
    match id {
        MENU_TOGGLE => Some(TrayAction::ToggleOverlay),
        MENU_SYNC_PAUSE => Some(TrayAction::ToggleSyncPause),
        MENU_COPY_LYRIC => Some(TrayAction::CopyLyricLine),
        MENU_SCREENSAVER => Some(TrayAction::ToggleScreensaver),
        MENU_PREVIEW_NOTCH => Some(TrayAction::PreviewNotch),
        MENU_AUTO_START => Some(TrayAction::ToggleAutoStart),
        MENU_SETTINGS => Some(TrayAction::OpenSettings),
        MENU_UPDATE => Some(TrayAction::OpenUpdate),
        MENU_QUIT => Some(TrayAction::Quit),
        _ => None,
    }
}
