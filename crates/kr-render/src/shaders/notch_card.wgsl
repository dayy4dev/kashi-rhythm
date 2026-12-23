// MacBook-style Dynamic Island notch cover card (pure SDF, single draw call).
// All uniform fields are vec4<f32> for exact Rust <-> WGSL 16-byte alignment.

struct NotchUniform {
    screen_info: vec4<f32>,   // (screen_w, screen_h, 0, 0)
    card_rect: vec4<f32>,     // (cur_x, 0, cur_w, cur_h)
    target_rect: vec4<f32>,   // (target_x, 0, target_w, target_h)
    params0: vec4<f32>,       // (radius, ear, opacity, content_opacity)
    params1: vec4<f32>,       // (scale, blur_enabled, frost, has_cover)
    params2: vec4<f32>,       // (progress_frac, playing, bar_left, bar_right)
    params3: vec4<f32>,       // (bar_y, bar_h, pad_x, cov_size)
    accent_color: vec4<f32>,  // (linear r, g, b, 1)
    wave0: vec4<f32>,         // (h0, h1, h2, h3) normalized 0..1
    wave1: vec4<f32>,         // (h4, 0, 0, 0)
};

@group(0) @binding(0) var cover_tex: texture_2d<f32>;
@group(0) @binding(1) var frosted_tex: texture_2d<f32>;
@group(0) @binding(2) var lin_sampler: sampler;
@group(0) @binding(3) var<uniform> u: NotchUniform;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) idx: u32) -> VsOut {
    let x = f32((idx & 1u) << 2u) - 1.0;
    let y = f32((idx & 2u) << 1u) - 1.0;
    var out: VsOut;
    out.pos = vec4<f32>(x, y, 0.0, 1.0);
    return out;
}

fn over(dst: vec4<f32>, src_premul: vec4<f32>) -> vec4<f32> {
    return src_premul + dst * (1.0 - src_premul.a);
}

fn over_straight(dst: vec4<f32>, rgb: vec3<f32>, a: f32) -> vec4<f32> {
    let ca = clamp(a, 0.0, 1.0);
    return over(dst, vec4<f32>(rgb * ca, ca));
}

fn sd_round_box(p: vec2<f32>, b: vec2<f32>, r: f32) -> f32 {
    let q = abs(p) - b + vec2<f32>(r);
    return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - r;
}

// Signed distance for a top-attached MacBook notch with concave top-left/right ears.
fn sd_notch(px: vec2<f32>, cx: f32, hw: f32, h: f32, r: f32, ear: f32) -> f32 {
    let ax = abs(px.x - cx);
    let y = px.y;
    let half = vec2<f32>(hw, h * 0.5);
    let c = vec2<f32>(ax, y - half.y);
    let rad = select(0.0, r, c.y > 0.0);
    let body = sd_round_box(c, half, rad);

    let ear_dx = ax - (hw + ear);
    let ear_dy = y - ear;
    let in_ear_box = max(max(hw - ax, ax - (hw + ear)), max(-y, y - ear));
    let outside_ear_circle = ear - length(vec2<f32>(ear_dx, ear_dy));
    let ear_sdf = max(in_ear_box, outside_ear_circle);
    return min(body, ear_sdf);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let px = in.pos.xy;
    let cur_x = u.card_rect.x;
    let cur_w = u.card_rect.z;
    let cur_h = u.card_rect.w;
    let radius = u.params0.x;
    let ear = u.params0.y;
    let card_opacity = u.params0.z;
    let content_alpha = u.params0.w;
    let s = u.params1.x;
    let blur_on = u.params1.y > 0.5;
    let frost = u.params1.z;
    let has_cover = u.params1.w > 0.5;

    let cx = cur_x + cur_w * 0.5;
    let hw = cur_w * 0.5;

    // Early reject outside the notch bounding region (plus 3 px AA margin).
    if px.x < cur_x - ear - 3.0 || px.x > cur_x + cur_w + ear + 3.0 || px.y > cur_h + 3.0 {
        discard;
    }

    let d_notch = sd_notch(px, cx, hw, cur_h, radius, ear);
    let mask = smoothstep(0.75, -0.75, d_notch);
    if mask <= 0.001 {
        discard;
    }

    // 1. Notch backdrop (solid black or frosted glass tinted by album cover).
    var bg_rgb = vec3<f32>(0.0);
    var bg_a = card_opacity;
    if blur_on {
        bg_rgb = vec3<f32>(0.003, 0.003, 0.0045); // ~#0A0A0E in linear
        if has_cover {
            let side = max(cur_w + 28.0 * s, cur_h + 12.0 * s);
            let f_uv = (px - vec2<f32>(cx, cur_h * 0.5)) / side + vec2<f32>(0.5);
            let frosted = textureSampleLevel(frosted_tex, lin_sampler, clamp(f_uv, vec2<f32>(0.0), vec2<f32>(1.0)), 0.0).rgb;
            let mix_w = 0.58 * card_opacity;
            bg_rgb = mix(bg_rgb, frosted, mix_w);
        } else {
            let t_diag = clamp(((px.x - cur_x) / max(cur_w, 1.0) + px.y / max(cur_h, 1.0)) * 0.5, 0.0, 1.0);
            let tint_a = mix(0.36, 0.10, t_diag) * card_opacity;
            bg_rgb = mix(bg_rgb, u.accent_color.rgb, tint_a);
        }
        if frost > 0.005 {
            let ty = clamp(px.y / max(cur_h, 1.0), 0.0, 1.0);
            let sheen = select(
                mix(1.0, 0.42, ty / 0.55),
                mix(0.42, 0.18, (ty - 0.55) / 0.45),
                ty > 0.55,
            );
            bg_rgb = mix(bg_rgb, vec3<f32>(1.0), frost * sheen * 0.55);
        }
    }

    var col = vec4<f32>(bg_rgb * bg_a, bg_a);

    // 2. Card interior elements (scaled around target center while morphing).
    if content_alpha > 0.01 {
        let t_left = u.target_rect.x;
        let t_w = u.target_rect.z;
        let t_h = u.target_rect.w;
        let t_center = vec2<f32>(t_left + t_w * 0.5, t_h * 0.5);
        let cscale = mix(0.94, 1.0, content_alpha);
        let lp = (px - t_center) / cscale + t_center;

        let pad_x = u.params3.z;
        let cov_size = u.params3.w;
        let cov_pos = vec2<f32>(t_left + pad_x, 14.0 * s);
        let cov_half = vec2<f32>(cov_size * 0.5);
        let cov_center = cov_pos + cov_half;
        let cov_rad = 11.0 * s;

        // Soft drop shadow behind album art sleeve.
        let d_sh1 = sd_round_box(lp - (cov_center + vec2<f32>(0.0, 2.4 * s)), cov_half + vec2<f32>(2.0 * s), cov_rad + 1.6 * s);
        col = over_straight(col, vec3<f32>(0.0), (1.0 - smoothstep(-1.0, 3.5 * s, d_sh1)) * 0.24 * content_alpha);

        // Cover artwork or minimal vinyl fallback sleeve.
        let d_cov = sd_round_box(lp - cov_center, cov_half, cov_rad);
        let cov_mask = smoothstep(0.75, -0.75, d_cov);
        if cov_mask > 0.001 {
            let c_uv = (lp - cov_pos) / max(cov_size, 1.0);
            var art_rgb = vec3<f32>(0.0);
            if has_cover {
                art_rgb = textureSampleLevel(cover_tex, lin_sampler, clamp(c_uv, vec2<f32>(0.0), vec2<f32>(1.0)), 0.0).rgb;
            } else {
                let diag = clamp((c_uv.x + c_uv.y) * 0.5, 0.0, 1.0);
                let c0 = mix(vec3<f32>(0.016, 0.016, 0.023), u.accent_color.rgb, 0.28);
                let c1 = mix(vec3<f32>(0.005, 0.005, 0.009), u.accent_color.rgb, 0.16);
                art_rgb = mix(c0, c1, diag);
                let dist_c = length(c_uv - vec2<f32>(0.5));
                let ring1 = 1.0 - smoothstep(0.0, 0.018, abs(dist_c - 0.40));
                let ring2 = 1.0 - smoothstep(0.0, 0.018, abs(dist_c - 0.31));
                let ring3 = 1.0 - smoothstep(0.0, 0.018, abs(dist_c - 0.22));
                art_rgb = mix(art_rgb, vec3<f32>(1.0), (ring1 * 0.11 + ring2 * 0.08 + ring3 * 0.06));
                let center_dot = 1.0 - smoothstep(0.065, 0.085, dist_c);
                art_rgb = mix(art_rgb, vec3<f32>(0.92), center_dot * 0.85);
            }
            col = over_straight(col, art_rgb, cov_mask * content_alpha);

            // Inner hairline specular rim on artwork.
            let cov_border = (1.0 - smoothstep(0.0, max(0.9, 1.0 * s), abs(d_cov + 0.5))) * cov_mask;
            col = over_straight(col, vec3<f32>(1.0), cov_border * 0.15 * content_alpha);
        }

        // 5-bar mini waveform on the right of the cover row.
        let bar_w = max(2.0, 2.6 * s);
        let gap = 3.2 * s;
        let total_wave_w = 5.0 * bar_w + 4.0 * gap;
        let wave_start_x = (t_left + t_w - pad_x) - total_wave_w;
        let wave_cy = cov_center.y;
        let wave_alpha = select(0.51, 0.91, u.params2.y > 0.5) * content_alpha;
        let heights = array<f32, 5>(u.wave0.x, u.wave0.y, u.wave0.z, u.wave0.w, u.wave1.x);
        for (var i = 0; i < 5; i++) {
            let h = max(bar_w, 18.0 * s * heights[i]);
            let bc = vec2<f32>(wave_start_x + f32(i) * (bar_w + gap) + bar_w * 0.5, wave_cy);
            let bd = sd_round_box(lp - bc, vec2<f32>(bar_w * 0.5, h * 0.5), bar_w * 0.5);
            let bm = smoothstep(0.75, -0.75, bd);
            col = over_straight(col, vec3<f32>(1.0), bm * wave_alpha);
        }

        // Progress bar track + fill.
        let frac = clamp(u.params2.x, 0.0, 1.0);
        let bar_left = u.params2.z;
        let bar_right = u.params2.w;
        let bar_w_full = max(30.0, bar_right - bar_left);
        let bar_y = u.params3.x;
        let bar_h = u.params3.y;
        let track_c = vec2<f32>(bar_left + bar_w_full * 0.5, bar_y);
        let d_track = sd_round_box(lp - track_c, vec2<f32>(bar_w_full * 0.5, bar_h * 0.5), bar_h * 0.5);
        let track_m = smoothstep(0.75, -0.75, d_track);
        col = over_straight(col, vec3<f32>(0.04, 0.04, 0.043), track_m * content_alpha);

        if frac > 0.005 {
            let fill_w = max(bar_h, bar_w_full * frac);
            let fill_c = vec2<f32>(bar_left + fill_w * 0.5, bar_y);
            let d_fill = sd_round_box(lp - fill_c, vec2<f32>(fill_w * 0.5, bar_h * 0.5), bar_h * 0.5);
            let fill_m = smoothstep(0.75, -0.75, d_fill);
            col = over_straight(col, vec3<f32>(0.42, 0.42, 0.45), fill_m * content_alpha);
        }
    }

    // 3. Hairline specular border along the outer notch silhouette (skipping top edge y = 0).
    if blur_on && px.y > 0.8 {
        let rim = smoothstep(max(1.0, 1.1 * s), 0.0, abs(d_notch + 0.5));
        col = over_straight(col, vec3<f32>(1.0), rim * 0.14);
    }

    return col * mask;
}
