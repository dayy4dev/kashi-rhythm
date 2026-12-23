// Dual Kawase pyramid blur shader (isotropic, alias-free for thin glyph strokes).
// Downsample extracts alpha into R8Unorm on the first pass, then cascades down
// and back up through smooth bilinear tent filters with zero plaid/grid artifacts.

struct KawaseUniform {
    half_pixel: vec2<f32>,
    offset: f32,
    _pad: f32,
};

@group(0) @binding(0) var src_tex: texture_2d<f32>;
@group(0) @binding(1) var src_sampler: sampler;
@group(0) @binding(2) var<uniform> params: KawaseUniform;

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

@fragment
fn fs_down_alpha(in: VsOut) -> @location(0) vec4<f32> {
    let hp = params.half_pixel * params.offset;
    var sum = textureSample(src_tex, src_sampler, in.uv).a * 4.0;
    sum += textureSample(src_tex, src_sampler, in.uv - hp).a;
    sum += textureSample(src_tex, src_sampler, in.uv + hp).a;
    sum += textureSample(src_tex, src_sampler, in.uv + vec2<f32>(hp.x, -hp.y)).a;
    sum += textureSample(src_tex, src_sampler, in.uv - vec2<f32>(hp.x, -hp.y)).a;
    return vec4<f32>(sum * 0.125, 0.0, 0.0, 1.0);
}

@fragment
fn fs_down(in: VsOut) -> @location(0) vec4<f32> {
    let hp = params.half_pixel * params.offset;
    var sum = textureSample(src_tex, src_sampler, in.uv).r * 4.0;
    sum += textureSample(src_tex, src_sampler, in.uv - hp).r;
    sum += textureSample(src_tex, src_sampler, in.uv + hp).r;
    sum += textureSample(src_tex, src_sampler, in.uv + vec2<f32>(hp.x, -hp.y)).r;
    sum += textureSample(src_tex, src_sampler, in.uv - vec2<f32>(hp.x, -hp.y)).r;
    return vec4<f32>(sum * 0.125, 0.0, 0.0, 1.0);
}

@fragment
fn fs_up(in: VsOut) -> @location(0) vec4<f32> {
    let hp = params.half_pixel * params.offset;
    var sum = 0.0;
    sum += textureSample(src_tex, src_sampler, in.uv + vec2<f32>(-hp.x * 2.0, 0.0)).r;
    sum += textureSample(src_tex, src_sampler, in.uv + vec2<f32>(-hp.x, hp.y)).r * 2.0;
    sum += textureSample(src_tex, src_sampler, in.uv + vec2<f32>(0.0, hp.y * 2.0)).r;
    sum += textureSample(src_tex, src_sampler, in.uv + vec2<f32>(hp.x, hp.y)).r * 2.0;
    sum += textureSample(src_tex, src_sampler, in.uv + vec2<f32>(hp.x * 2.0, 0.0)).r;
    sum += textureSample(src_tex, src_sampler, in.uv + vec2<f32>(hp.x, -hp.y)).r * 2.0;
    sum += textureSample(src_tex, src_sampler, in.uv + vec2<f32>(0.0, -hp.y * 2.0)).r;
    sum += textureSample(src_tex, src_sampler, in.uv + vec2<f32>(-hp.x, -hp.y)).r * 2.0;
    return vec4<f32>(sum / 12.0, 0.0, 0.0, 1.0);
}
