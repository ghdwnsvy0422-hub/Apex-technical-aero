struct Canvas {
  size: vec4f,
}

@group(0) @binding(0) var<uniform> canvas: Canvas;
@group(0) @binding(1) var glyphs: texture_2d<f32>;
@group(0) @binding(2) var glyph_sampler: sampler;
@group(0) @binding(3) var pictures: texture_2d<f32>;

struct Ink {
  @builtin(position) clip: vec4f,
  @location(0) uv: vec2f,
  @location(1) colour: vec4f,
}

@vertex fn overlay_vertex(@location(0) pos: vec2f, @location(1) uv: vec2f, @location(2) colour: vec4f) -> Ink {
  let clip = vec2f(pos.x / canvas.size.x * 2.0 - 1.0, 1.0 - pos.y / canvas.size.y * 2.0);
  return Ink(vec4f(clip, 0.0, 1.0), uv, colour);
}

fn diode(p: vec2f) -> f32 {
  let s = vec2f(1.0, 1.7320508);
  let a = p / s;
  let b = a + 0.5;
  return min(length((a - round(a)) * s), length((b - round(b)) * s));
}

fn lamp(p: vec2f, lit: f32, edge: f32) -> vec4f {
  let r = length(p);
  let near = diode(p * 5.6);
  let dots = smoothstep(0.44, 0.20, near) * smoothstep(0.97, 0.86, r);
  let core = smoothstep(0.24, 0.02, near) * dots;
  let middle = 1.0 - 0.45 * r * r;
  let sky = smoothstep(0.35, 1.0, r) * smoothstep(0.1, -0.9, p.y) * 0.035;
  let cold = vec3f(0.012, 0.005, 0.005) + dots * vec3f(0.040, 0.012, 0.011) + sky;
  let hot = (vec3f(0.50, 0.006, 0.003) + dots * vec3f(0.62, 0.050, 0.020) + core * vec3f(0.0, 0.46, 0.26)) * middle;
  let shade = 1.0 - smoothstep(-0.42, -0.86, p.y + p.x * p.x * 0.35) * mix(0.75, 0.30, lit);
  let lens = mix(cold, hot, lit) * shade;
  let hood = smoothstep(0.30, -0.25, p.y);
  let rim = vec3f(0.018) + vec3f(0.085, 0.088, 0.092) * hood * smoothstep(1.05, 1.18, r) + lit * vec3f(0.16, 0.003, 0.002) * smoothstep(1.16, 1.0, r);
  let outer = mix(1.10, 1.20, hood);
  let solid = 1.0 - smoothstep(outer - edge, outer + edge, r);
  let glow = lit * 0.34 * exp(-(r - 1.0) * 2.5) * smoothstep(2.2, 1.5, r) * (1.0 - solid);
  let colour = mix(rim, lens, 1.0 - smoothstep(1.0 - edge, 1.0 + edge, r));
  let alpha = solid + glow;
  return vec4f((colour * solid + vec3f(1.0, 0.025, 0.010) * glow) / max(alpha, 1e-4), alpha);
}

fn inked(in: Ink) -> vec4f {
  let coverage = textureSampleLevel(glyphs, glyph_sampler, max(in.uv, vec2f(0.0)), 0.0).r;
  let alpha = in.colour.a * select(coverage, 1.0, in.uv.x < 0.0);
  return vec4f(in.colour.rgb, alpha);
}

@fragment fn menu_fragment(in: Ink) -> @location(0) vec4f {
  let picture = textureSample(pictures, glyph_sampler, in.uv - vec2f(2.0, 0.0));
  if (in.uv.x >= 1.5) {
    return picture * in.colour;
  }
  return inked(in);
}

@fragment fn overlay_fragment(in: Ink) -> @location(0) vec4f {
  let edge = fwidth(in.uv.y);
  if (in.uv.x < -5.0) {
    let made = lamp(in.uv + vec2f(10.0, 0.0), in.colour.r, edge);
    return vec4f(made.rgb, made.a * in.colour.a);
  }
  return inked(in);
}
