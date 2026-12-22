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
  return inked(in);
}
