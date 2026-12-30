use cosmic_text::{FontSystem, SwashCache, Weight};
use kr_core::config::Config;

use super::super::helpers::{rgb_arr_u32, rgb_u32};
use super::super::sprite::build_sprite;
use super::{CachedSprite, SPRITE_CACHE_CAP, SpriteKey, StageRenderer};

impl StageRenderer {
    #[allow(clippy::too_many_arguments)]
    pub(in crate::stage_render) fn get_or_build_sprite(
        &mut self,
        font_system: &mut FontSystem,
        swash_cache: &mut SwashCache,
        text: &str,
        font_name: &str,
        px_size: f32,
        weight: Weight,
        italic: bool,
        cfg: &Config,
        scale: f32,
        fill_rgb: [u8; 3],
        glow_rgb: [u8; 3],
        glow_mult: f32,
        shadow_enable: bool,
        grad: Option<([[u8; 3]; 3], f32, f32)>,
        is_hero: bool,
        white_mode: bool,
    ) -> CachedSprite {
        self.get_or_build_sprite_impl(
            font_system,
            swash_cache,
            text,
            font_name,
            px_size,
            weight,
            italic,
            cfg,
            scale,
            fill_rgb,
            glow_rgb,
            glow_mult,
            shadow_enable,
            grad,
            is_hero,
            white_mode,
            None,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub(in crate::stage_render) fn get_or_build_sub_sprite(
        &mut self,
        font_system: &mut FontSystem,
        swash_cache: &mut SwashCache,
        text: &str,
        font_name: &str,
        px_size: f32,
        weight: Weight,
        italic: bool,
        cfg: &Config,
        scale: f32,
        fill_rgb: [u8; 3],
        glow_rgb: [u8; 3],
        shadow_enable: bool,
        outline_override: (bool, f32, [u8; 3]),
        white_mode: bool,
    ) -> CachedSprite {
        self.get_or_build_sprite_impl(
            font_system,
            swash_cache,
            text,
            font_name,
            px_size,
            weight,
            italic,
            cfg,
            scale,
            fill_rgb,
            glow_rgb,
            0.0,
            shadow_enable,
            None,
            false,
            white_mode,
            Some(outline_override),
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn get_or_build_sprite_impl(
        &mut self,
        font_system: &mut FontSystem,
        swash_cache: &mut SwashCache,
        text: &str,
        font_name: &str,
        px_size: f32,
        weight: Weight,
        italic: bool,
        cfg: &Config,
        scale: f32,
        fill_rgb: [u8; 3],
        glow_rgb: [u8; 3],
        glow_mult: f32,
        shadow_enable: bool,
        grad: Option<([[u8; 3]; 3], f32, f32)>,
        is_hero: bool,
        white_mode: bool,
        outline_override: Option<(bool, f32, [u8; 3])>,
    ) -> CachedSprite {
        self.lru_clock = self.lru_clock.wrapping_add(1);
        let raster_scale = self.raster_scale.clamp(0.75, 3.0);
        let (out_on, out_w, out_rgb) = outline_override.unwrap_or((
            cfg.outline.enabled,
            cfg.outline.width,
            [
                cfg.outline.color.r,
                cfg.outline.color.g,
                cfg.outline.color.b,
            ],
        ));
        let key = SpriteKey {
            text: text.to_owned(),
            font: font_name.to_owned(),
            px_size: px_size.round() as u32,
            weight: weight.0,
            italic,
            shadow_on: shadow_enable && cfg.shadow.enabled,
            shadow_op_x100: (cfg.shadow.opacity * 100.0).round() as u32,
            shadow_blur_x100: (cfg.shadow.blur * 100.0).round() as u32,
            shadow_dx: cfg.shadow.offset_x,
            shadow_dy: cfg.shadow.offset_y,
            shadow_col: rgb_u32(cfg.shadow.color),
            glow_on: glow_mult > 0.01 && cfg.glow.enabled,
            glow_int_x100: (cfg.glow.intensity * glow_mult * 100.0).round() as u32,
            outline_on: out_on && out_w >= 0.3,
            outline_w_x10: (out_w * 10.0).round() as u32,
            outline_col: rgb_arr_u32(out_rgb),
            depth_on: cfg.depth.enabled
                && cfg.depth.layers > 0
                && outline_override.is_none()
                && (weight == Weight::BLACK || (!cfg.font_bold && weight == Weight::NORMAL)),
            depth_layers: cfg.depth.layers,
            depth_dx: cfg.depth.offset_x,
            depth_dy: cfg.depth.offset_y,
            depth_col: rgb_u32(cfg.depth.color),
            fill_key: rgb_arr_u32(fill_rgb),
            glow_col: rgb_arr_u32(glow_rgb),
            grad_a: grad.map_or(0, |(p, _, _)| rgb_arr_u32(p[0])),
            grad_b: grad.map_or(0, |(p, _, _)| rgb_arr_u32(p[1])),
            grad_c: grad.map_or(0, |(p, _, _)| rgb_arr_u32(p[2])),
            grad_x0_x10: grad.map_or(0, |(_, x0, _)| (x0 * 10.0).round() as i32),
            grad_w_x10: grad.map_or(0, |(_, _, gw)| (gw * 10.0).round() as i32),
            raster_scale_x100: (raster_scale * 100.0).round() as u32,
            white_mode,
            is_hero,
            use_gradient: grad.is_some(),
        };

        if let Some(hit) = self.sprites.get_mut(&key) {
            hit.last_used = self.lru_clock;
            return hit.clone();
        }

        let sp = build_sprite(
            font_system,
            swash_cache,
            text,
            font_name,
            px_size,
            raster_scale,
            weight,
            italic,
            cfg,
            scale,
            fill_rgb,
            glow_rgb,
            glow_mult,
            shadow_enable,
            grad,
            is_hero,
            white_mode,
            outline_override,
            self.lru_clock,
        );
        if self.sprites.len() >= SPRITE_CACHE_CAP
            && let Some(oldest_key) = self
                .sprites
                .iter()
                .min_by_key(|(_, v)| v.last_used)
                .map(|(k, _)| k.clone())
        {
            self.sprites.remove(&oldest_key);
        }
        self.sprites.insert(key, sp.clone());
        sp
    }
}
