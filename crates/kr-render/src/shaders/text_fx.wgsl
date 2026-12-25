struct FxUniform {
    texel_size: vec2<f32>,
    shadow_offset_uv: vec2<f32>,
    shadow_color: vec4<f32>,
    glow_color: vec4<f32>,
    outline_color: vec4<f32>,
    outline_radius_px: f32,
    shadow_sharp: f32,
    shadow_blur_norm: f32,
    global_opacity: f32,
};

@group(0) @binding(0) var mask_tex: texture_2d<f32>;
@group(0) @binding(1) var tight_blur_tex: texture_2d<f32>;
@group(0) @binding(2) var mid_blur_tex: texture_2d<f32>;
@group(0) @binding(3) var wide_blur_tex: texture_2d<f32>;
@group(0) @binding(4) var lin_sampler: sampler;
@group(0) @binding(5) var<uniform> fx: FxUniform;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) idx: u32) -> VsOut {
    let x = f32((idx & 1u) << 2u) - 1.0;
    let y = f32((idx & 2u) << 1u) - 1.0;
    var out: VsOut;
    out.pos = vec4<f32>(x, y, 0.0, 1.0);
    out.uv = vec2<f32>(0.5 * (x + 1.0), 0.5 * (1.0 - y));
    return out;
}

fn over(dst: vec4<f32>, src_premul: vec4<f32>) -> vec4<f32> {
    return src_premul + dst * (1.0 - src_premul.a);
}

fn ign(p: vec2<f32>) -> f32 {
    return fract(52.9829189 * fract(dot(p, vec2<f32>(0.06711056, 0.00583715))));
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    var out = vec4<f32>(0.0);
    let dither = (ign(in.pos.xy) - 0.5) / 255.0;

    if fx.shadow_color.a > 0.005 {
        let s_uv = in.uv - fx.shadow_offset_uv;
        var s_a = 0.0;
        if fx.shadow_sharp > 0.5 {
            s_a = textureSample(mask_tex, lin_sampler, s_uv).a;
        } else {
            let t = clamp(fx.shadow_blur_norm, 0.0, 1.0);
            let tight_s = textureSample(tight_blur_tex, lin_sampler, s_uv).r;
            let mid_s = textureSample(mid_blur_tex, lin_sampler, s_uv).r;
            let wide_s = textureSample(wide_blur_tex, lin_sampler, s_uv).r;
            let low = mix(tight_s, mid_s, clamp(t * 2.0, 0.0, 1.0));
            let high = mix(mid_s, wide_s, clamp(t * 2.0 - 1.0, 0.0, 1.0));
            s_a = select(low, high, t > 0.5);
        }
        let a = clamp(s_a * fx.shadow_color.a * 1.15, 0.0, 1.0);
        out = over(out, vec4<f32>(fx.shadow_color.rgb * a, a));
    }

    if fx.glow_color.a > 0.005 {
        let g_tight = textureSample(mid_blur_tex, lin_sampler, in.uv).r;
        let g_wide = textureSample(wide_blur_tex, lin_sampler, in.uv).r;
        let tight_a = clamp(g_tight * 1.30, 0.0, 1.0);
        let wide_a = clamp(g_wide * 1.55, 0.0, 1.0);
        let raw_a = (wide_a * 0.58 + tight_a * 0.42) * fx.glow_color.a;
        let a = select(0.0, clamp(raw_a + dither, 0.0, 1.0), raw_a > 0.002);
        out = over(out, vec4<f32>(fx.glow_color.rgb * a, a));
    }

    if fx.outline_color.a > 0.5 && fx.outline_radius_px > 0.1 {
        let r = fx.texel_size * fx.outline_radius_px;
        let d = r * 0.70710678;
        var oa = 0.0;
        oa = max(oa, textureSample(mask_tex, lin_sampler, in.uv + vec2<f32>( r.x,  0.0)).a);
        oa = max(oa, textureSample(mask_tex, lin_sampler, in.uv + vec2<f32>(-r.x,  0.0)).a);
        oa = max(oa, textureSample(mask_tex, lin_sampler, in.uv + vec2<f32>( 0.0,  r.y)).a);
        oa = max(oa, textureSample(mask_tex, lin_sampler, in.uv + vec2<f32>( 0.0, -r.y)).a);
        oa = max(oa, textureSample(mask_tex, lin_sampler, in.uv + vec2<f32>( d.x,  d.y)).a);
        oa = max(oa, textureSample(mask_tex, lin_sampler, in.uv + vec2<f32>(-d.x,  d.y)).a);
        oa = max(oa, textureSample(mask_tex, lin_sampler, in.uv + vec2<f32>( d.x, -d.y)).a);
        oa = max(oa, textureSample(mask_tex, lin_sampler, in.uv + vec2<f32>(-d.x, -d.y)).a);
        let a = clamp(oa, 0.0, 1.0);
        out = over(out, vec4<f32>(fx.outline_color.rgb * a, a));
    }

    let fg = textureSample(mask_tex, lin_sampler, in.uv);
    out = over(out, fg);
    return out * clamp(fx.global_opacity, 0.0, 1.0);
}
