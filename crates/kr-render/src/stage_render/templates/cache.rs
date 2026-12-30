use std::collections::HashMap;
use std::sync::Arc;

use cosmic_text::{Attrs, Buffer, Family, FontSystem, Metrics, Shaping, Style, SwashCache, Weight};
use kr_core::config::{EditTemplate, Position};
use kr_core::lyrics::model::Line;
use kr_core::stage::edit_template::TemplatePlan;
use tiny_skia::Pixmap;

use crate::fonts::pick_installed_family;

pub(super) const PLAN_CACHE_CAP: usize = 8;
pub(super) const SPRITE_CACHE_CAP: usize = 40;
pub(super) const PAPER_CACHE_CAP: usize = 32;
pub(super) const STRIP_CACHE_CAP: usize = 6;
pub(super) const BLOCK_SUB_CACHE_CAP: usize = 8;
const EM_CACHE_CAP: usize = 192;
const PROBE_PX: f32 = 100.0;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct PlanKey {
    line_bits: u64,
    end_bits: u64,
    chars_len: usize,
    text_hash: u64,
    adlib_hash: u64,
    paper_romaji: bool,
    romaji_hash: u64,
    adlib_romaji_hash: u64,
    romaji_font: String,
    romaji_bold: bool,
    romaji_italic: bool,
    idx: usize,
    template: u8,
    align: u8,
    screen_w: u32,
    screen_h: u32,
    size_x100: u32,
    block_pillars: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct EmKey {
    text: String,
    family: String,
    weight: u16,
    italic: bool,
    tracking_x100: u16,
    stretch_x100: u16,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) struct TplSpriteKey {
    pub(super) text: String,
    pub(super) family: &'static str,
    pub(super) px_q: u32,
    pub(super) weight: u16,
    pub(super) italic: bool,
    pub(super) tracking_x100: u16,
    pub(super) stretch_x100: u16,
    pub(super) fill_u32: u32,
    pub(super) grad_a: u32,
    pub(super) grad_b: u32,
    pub(super) grad_c: u32,
    pub(super) use_grad: bool,
    pub(super) upright: bool,
    pub(super) shadow_alpha_x100: u8,
    pub(super) outline_w_x10: u8,
    pub(super) outline_u32: u32,
}

#[derive(Clone)]
pub(super) struct TplSprite {
    pub(super) pixmap: Arc<Pixmap>,
    pub(super) pad: f32,
    pub(super) cap_h: f32,
    pub(super) ascent: f32,
    pub(super) text_w: f32,
    pub(super) last_used: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) struct PaperKey {
    pub(super) text: String,
    pub(super) romaji: String,
    pub(super) romaji_font: String,
    pub(super) romaji_bold: bool,
    pub(super) romaji_italic: bool,
    pub(super) romaji_op_x100: u8,
    pub(super) romaji_outline_w_x10: u8,
    pub(super) romaji_outline_rgb: u32,
    pub(super) family: &'static str,
    pub(super) px_q: u32,
    pub(super) seed: u64,
    pub(super) dark: bool,
    pub(super) washi: bool,
    pub(super) washi_rgb: u32,
    pub(super) is_adlib: bool,
}

#[derive(Clone)]
pub(super) struct PaperSprite {
    pub(super) pixmap: Arc<Pixmap>,
    pub(super) em_px: f32,
    pub(super) last_used: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) struct StripKey {
    pub(super) text: String,
    pub(super) font: String,
    pub(super) px_q: u32,
    pub(super) w_q: u32,
    pub(super) h_q: u32,
    pub(super) bold: bool,
    pub(super) italic: bool,
    pub(super) dark: bool,
    pub(super) is_romaji: bool,
    pub(super) is_note: bool,
    pub(super) washi_rgb: u32,
    pub(super) op_x100: u8,
    pub(super) outline_w_x10: u8,
    pub(super) outline_rgb: u32,
}

#[derive(Clone)]
pub(super) struct StripSprite {
    pub(super) pixmap: Arc<Pixmap>,
    pub(super) last_used: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) struct BlockSubKey {
    pub(super) text: String,
    pub(super) font: String,
    pub(super) px_q: u32,
    pub(super) w_q: u32,
    pub(super) h_q: u32,
    pub(super) bold: bool,
    pub(super) italic: bool,
    pub(super) fill_u32: u32,
    pub(super) shadow_x100: u8,
    pub(super) outline_w_x10: u8,
    pub(super) outline_u32: u32,
    pub(super) ssaa: u8,
}

#[derive(Clone)]
pub(super) struct BlockSubSprite {
    pub(super) pixmap: Arc<Pixmap>,
    pub(super) last_used: u64,
}

#[derive(Clone, Copy)]
pub(super) struct TemplateFonts {
    pub(super) block_light: &'static str,
    pub(super) block_heavy: &'static str,
    pub(super) hand_fam: &'static str,
    pub(super) ed_sans: &'static str,
    pub(super) ed_serif: &'static str,
}

impl Default for TemplateFonts {
    fn default() -> Self {
        Self {
            block_light: "Segoe UI Variable Display",
            block_heavy: "Segoe UI Variable Display",
            hand_fam: "Segoe UI Variable Display",
            ed_sans: "Segoe UI Variable Display",
            ed_serif: "Segoe UI Variable Display",
        }
    }
}

pub(crate) struct TemplateRenderer {
    pub(super) loaded_font_bits: u8,
    fonts_bits: Option<u8>,
    fonts: TemplateFonts,
    plans: HashMap<PlanKey, TemplatePlan>,
    em_widths: HashMap<EmKey, f32>,
    cap_ratios: HashMap<(String, u16, bool), f32>,
    pub(super) sprites: HashMap<TplSpriteKey, TplSprite>,
    pub(super) papers: HashMap<PaperKey, PaperSprite>,
    pub(super) paper_strips: HashMap<StripKey, StripSprite>,
    pub(super) block_subs: HashMap<BlockSubKey, BlockSubSprite>,
    pub(super) lru_clock: u64,
}

impl Default for TemplateRenderer {
    fn default() -> Self {
        Self::new()
    }
}

impl TemplateRenderer {
    pub(crate) fn new() -> Self {
        Self {
            loaded_font_bits: 0,
            fonts_bits: None,
            fonts: TemplateFonts::default(),
            plans: HashMap::new(),
            em_widths: HashMap::new(),
            cap_ratios: HashMap::new(),
            sprites: HashMap::new(),
            papers: HashMap::new(),
            paper_strips: HashMap::new(),
            block_subs: HashMap::new(),
            lru_clock: 0,
        }
    }

    pub(super) fn resolved_fonts(&mut self, font_system: &mut FontSystem) -> TemplateFonts {
        if self.fonts_bits != Some(self.loaded_font_bits) {
            self.fonts = TemplateFonts {
                block_light: pick_installed_family(
                    font_system,
                    &["Bahnschrift", "DIN Alternate", "Barlow"],
                    "Segoe UI Variable Display",
                ),
                block_heavy: pick_installed_family(
                    font_system,
                    &["Impact", "Anton", "Oswald", "Arial Black"],
                    "Segoe UI Variable Display",
                ),
                hand_fam: pick_installed_family(
                    font_system,
                    &["Ink Free", "Segoe Print", "Comic Sans MS"],
                    "Segoe UI Variable Display",
                ),
                ed_sans: pick_installed_family(
                    font_system,
                    &["Bahnschrift", "Segoe UI Variable Display"],
                    "Segoe UI Variable Display",
                ),
                ed_serif: pick_installed_family(
                    font_system,
                    &["Georgia", "Constantia", "Times New Roman"],
                    "Segoe UI Variable Display",
                ),
            };
            self.fonts_bits = Some(self.loaded_font_bits);
        }
        self.fonts
    }

    pub(crate) fn clear_cache(&mut self) {
        self.plans.clear();
        self.em_widths.clear();
        self.cap_ratios.clear();
        self.sprites.clear();
        self.papers.clear();
        self.paper_strips.clear();
        self.block_subs.clear();
    }

    pub(crate) fn clear_inactive(&mut self, active: EditTemplate) {
        self.plans.clear();
        match active {
            EditTemplate::Original => {
                self.sprites.clear();
                self.papers.clear();
                self.paper_strips.clear();
                self.block_subs.clear();
            }
            EditTemplate::Paper => {
                self.sprites.clear();
                self.block_subs.clear();
            }
            EditTemplate::Block | EditTemplate::Editorial => {
                self.papers.clear();
                self.paper_strips.clear();
            }
        }
    }

    pub(super) fn cap_ratio(
        &mut self,
        font_system: &mut FontSystem,
        swash_cache: &mut SwashCache,
        family: &str,
        weight: Weight,
        italic: bool,
    ) -> f32 {
        let key = (family.to_owned(), weight.0, italic);
        if let Some(&r) = self.cap_ratios.get(&key) {
            return r;
        }
        let mut buf = Buffer::new(font_system, Metrics::new(PROBE_PX, PROBE_PX * 1.25));
        buf.set_size(None, None);
        let attrs = Attrs::new()
            .family(Family::Name(family))
            .weight(weight)
            .style(if italic { Style::Italic } else { Style::Normal });
        buf.set_text("H", &attrs, Shaping::Advanced, None);
        buf.shape_until_scroll(font_system, false);
        let mut top = f32::INFINITY;
        let mut bot = f32::NEG_INFINITY;
        if let Some(run) = buf.layout_runs().next() {
            for g in run.glyphs {
                let p = g.physical((0.0, 0.0), 1.0);
                if let Some(img) = swash_cache.get_image(font_system, p.cache_key)
                    && img.placement.height > 0
                {
                    let gtop = p.y as f32 - img.placement.top as f32;
                    top = top.min(gtop);
                    bot = bot.max(gtop + img.placement.height as f32);
                }
            }
        }
        let ratio = if bot > top && bot.is_finite() && top.is_finite() {
            ((bot - top) / PROBE_PX).clamp(0.45, 1.05)
        } else {
            0.72
        };
        self.cap_ratios.insert(key, ratio);
        ratio
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn measure_px_dyn(
        &mut self,
        font_system: &mut FontSystem,
        swash_cache: &mut SwashCache,
        text: &str,
        family: &str,
        weight: Weight,
        italic: bool,
        px: f32,
    ) -> f32 {
        if text.is_empty() {
            return 0.0;
        }
        let em = self.measure_em(
            font_system,
            swash_cache,
            text,
            family,
            weight,
            italic,
            1.0,
            1.0,
        );
        let cap_r = self.cap_ratio(font_system, swash_cache, family, weight, italic);
        em * px * cap_r
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn measure_em(
        &mut self,
        font_system: &mut FontSystem,
        swash_cache: &mut SwashCache,
        text: &str,
        family: &str,
        weight: Weight,
        italic: bool,
        tracking: f32,
        stretch_x: f32,
    ) -> f32 {
        if text.is_empty() {
            return 0.4;
        }
        let key = EmKey {
            text: text.to_owned(),
            family: family.to_owned(),
            weight: weight.0,
            italic,
            tracking_x100: (tracking * 100.0).round() as u16,
            stretch_x100: (stretch_x * 100.0).round() as u16,
        };
        if let Some(&w) = self.em_widths.get(&key) {
            return w;
        }
        let cap_h =
            (PROBE_PX * self.cap_ratio(font_system, swash_cache, family, weight, italic)).max(12.0);
        let mut buf = Buffer::new(font_system, Metrics::new(PROBE_PX, PROBE_PX * 1.25));
        buf.set_size(None, None);
        let attrs = Attrs::new()
            .family(Family::Name(family))
            .weight(weight)
            .style(if italic { Style::Italic } else { Style::Normal });
        buf.set_text(text, &attrs, Shaping::Advanced, None);
        buf.shape_until_scroll(font_system, false);
        let mut raw_w = 0.0_f32;
        let mut glyph_count = 0usize;
        if let Some(run) = buf.layout_runs().next() {
            raw_w = run.line_w;
            glyph_count = run.glyphs.len();
        }
        let extra = if tracking > 1.0 && glyph_count > 1 {
            (tracking - 1.0) * PROBE_PX * 0.45 * (glyph_count - 1) as f32
        } else {
            0.0
        };
        let em = (((raw_w + extra) * stretch_x) / cap_h).max(0.22);
        if self.em_widths.len() >= EM_CACHE_CAP {
            self.em_widths.clear();
        }
        self.em_widths.insert(key, em);
        em
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn get_or_build_plan(
        &mut self,
        font_system: &mut FontSystem,
        swash_cache: &mut SwashCache,
        template: EditTemplate,
        lines: &[Line],
        word_lines: &HashMap<String, usize>,
        idx: usize,
        align: Position,
        screen_w: f32,
        screen_h: f32,
        size: f32,
        block_pillars: bool,
        paper_romaji: bool,
        romaji_font: &str,
        romaji_bold: bool,
        romaji_italic: bool,
    ) -> Option<TemplatePlan> {
        let line = lines.get(idx)?;
        let use_paper_romaji = template == EditTemplate::Paper && paper_romaji;
        let romaji_hash = if use_paper_romaji {
            let mut h = 0xcbf2_9ce4_8422_2325u64;
            for sp in &line.romaji_spans {
                for b in (sp.byte_start as u64).to_le_bytes() {
                    h ^= b as u64;
                    h = h.wrapping_mul(0x0100_0000_01b3);
                }
                for b in (sp.byte_end as u64).to_le_bytes() {
                    h ^= b as u64;
                    h = h.wrapping_mul(0x0100_0000_01b3);
                }
                for b in sp.reading.as_bytes() {
                    h ^= *b as u64;
                    h = h.wrapping_mul(0x0100_0000_01b3);
                }
            }
            h
        } else {
            0
        };
        let adlib_romaji_hash = if use_paper_romaji {
            kr_core::stage::edit_template::line_seed(idx, &line.adlib_romaji)
        } else {
            0
        };
        let key = PlanKey {
            line_bits: line.time_secs.to_bits(),
            end_bits: line.end_secs.map_or(0, f64::to_bits),
            chars_len: line.chars.as_ref().map_or(0, Vec::len),
            text_hash: kr_core::stage::edit_template::line_seed(idx, &line.text),
            adlib_hash: kr_core::stage::edit_template::line_seed(idx, &line.adlib),
            paper_romaji: use_paper_romaji,
            romaji_hash,
            adlib_romaji_hash,
            romaji_font: if use_paper_romaji {
                romaji_font.to_owned()
            } else {
                String::new()
            },
            romaji_bold: use_paper_romaji && romaji_bold,
            romaji_italic: use_paper_romaji && romaji_italic,
            idx,
            template: match template {
                EditTemplate::Original => 0,
                EditTemplate::Block => 1,
                EditTemplate::Paper => 2,
                EditTemplate::Editorial => 3,
            },
            align: match align {
                Position::Left => 0,
                Position::Center => 1,
                Position::Right => 2,
            },
            screen_w: screen_w.round() as u32,
            screen_h: screen_h.round() as u32,
            size_x100: (size * 100.0).round() as u32,
            block_pillars,
        };
        if let Some(hit) = self.plans.get(&key) {
            return Some(hit.clone());
        }

        let fonts = self.resolved_fonts(font_system);
        let block_light = fonts.block_light;
        let block_heavy = fonts.block_heavy;
        let hand_fam = fonts.hand_fam;
        let ed_sans = fonts.ed_sans;
        let ed_serif = fonts.ed_serif;

        let plan = kr_core::stage::edit_template::plan_template_opts(
            template,
            idx,
            lines,
            word_lines,
            align,
            screen_w,
            screen_h,
            size,
            block_pillars,
            use_paper_romaji,
            romaji_italic,
            &mut |text, heavy, italic, upright| match template {
                EditTemplate::Block => {
                    if heavy {
                        let w = if block_heavy.eq_ignore_ascii_case("Impact") {
                            Weight::NORMAL
                        } else {
                            Weight::BLACK
                        };
                        let stretch_x = if upright { 1.0 } else { 1.14 };
                        self.measure_em(
                            font_system,
                            swash_cache,
                            text,
                            block_heavy,
                            w,
                            false,
                            1.0,
                            stretch_x,
                        )
                    } else {
                        self.measure_em(
                            font_system,
                            swash_cache,
                            text,
                            block_light,
                            Weight::BOLD,
                            false,
                            1.18,
                            1.0,
                        )
                    }
                }
                EditTemplate::Paper => {
                    if heavy {
                        self.measure_em(
                            font_system,
                            swash_cache,
                            text,
                            romaji_font,
                            if romaji_bold {
                                Weight::SEMIBOLD
                            } else {
                                Weight::NORMAL
                            },
                            italic,
                            1.0,
                            1.0,
                        )
                    } else {
                        self.measure_em(
                            font_system,
                            swash_cache,
                            text,
                            hand_fam,
                            Weight::NORMAL,
                            false,
                            1.0,
                            1.0,
                        )
                    }
                }
                EditTemplate::Editorial => {
                    if italic {
                        self.measure_em(
                            font_system,
                            swash_cache,
                            text,
                            ed_serif,
                            Weight::NORMAL,
                            true,
                            1.0,
                            1.0,
                        )
                    } else {
                        self.measure_em(
                            font_system,
                            swash_cache,
                            text,
                            ed_sans,
                            Weight::BOLD,
                            false,
                            1.04,
                            1.0,
                        )
                    }
                }
                EditTemplate::Original => 0.6,
            },
        )?;
        if self.plans.len() >= PLAN_CACHE_CAP {
            self.plans.clear();
        }
        self.plans.insert(key, plan.clone());
        Some(plan)
    }
}
