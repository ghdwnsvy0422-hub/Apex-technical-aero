struct Post {
  inverse_view_proj: mat4x4f,
  view_proj: mat4x4f,
  size: vec4f,
  look: vec4f,
  extra: vec4f,
}

@group(0) @binding(0) var<uniform> post: Post;
@group(0) @binding(1) var smooth_sampler: sampler;
@group(0) @binding(2) var first: texture_2d<f32>;
@group(0) @binding(3) var second: texture_2d<f32>;
@group(0) @binding(4) var scene_depth: texture_depth_2d;

struct Screen {
  @builtin(position) clip: vec4f,
  @location(0) uv: vec2f,
}

@vertex fn screen_vertex(@builtin(vertex_index) index: u32) -> Screen {
  let uv = vec2f(f32((index << 1u) & 2u), f32(index & 2u));
  return Screen(vec4f(uv * 2.0 - 1.0, 0.0, 1.0), vec2f(uv.x, 1.0 - uv.y));
}

fn decode_normal(e: vec2f) -> vec3f {
  var n = vec3f(e, 1.0 - abs(e.x) - abs(e.y));
  let t = max(-n.z, 0.0);
  n.x += select(t, -t, n.x >= 0.0);
  n.y += select(t, -t, n.y >= 0.0);
  return normalize(n);
}

fn world_at(uv: vec2f, depth: f32) -> vec3f {
  let clip = vec4f(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, depth, 1.0);
  let world = post.inverse_view_proj * clip;
  return world.xyz / world.w;
}

fn interleaved(p: vec2f) -> f32 {
  return fract(52.9829189 * fract(dot(p, vec2f(0.06711056, 0.00583715))));
}

@fragment fn occlusion_fragment(in: Screen) -> @location(0) vec4f {
  let size = vec2i(textureDimensions(scene_depth));
  let pixel = vec2i(in.clip.xy);
  let depth = textureLoad(scene_depth, pixel, 0);
  if (depth <= 0.00002) { return vec4f(1.0); }
  let p = world_at(in.uv, depth);
  let n = decode_normal(textureLoad(first, pixel, 0).zw);
  let distance = 0.1 / depth;
  let reach = 0.95;
  let radius = clamp(reach * post.extra.x / distance, 3.0, 110.0);
  let start = interleaved(in.clip.xy) * 6.28318;
  var total = 0.0;
  let count = 16;
  for (var i = 0; i < count; i++) {
    let t = (f32(i) + 0.5) / f32(count);
    let angle = start + f32(i) * 2.399963;
    let at = pixel + vec2i(vec2f(cos(angle), sin(angle)) * radius * t);
    if (any(at < vec2i(0)) || any(at >= size)) { continue; }
    let other = textureLoad(scene_depth, at, 0);
    if (other <= 0.00002) { continue; }
    let v = world_at((vec2f(at) + 0.5) / vec2f(size), other) - p;
    let square = dot(v, v);
    let falloff = max(1.0 - square / (reach * reach * 1.6), 0.0);
    total += max(dot(v, n) - 0.004 - distance * 0.0006, 0.0) / (square + 0.012) * falloff * mix(0.12, 1.0, t);
  }
  let ao = pow(clamp(1.0 - total * 2.0 * 0.62 / f32(count), 0.0, 1.0), 1.5);
  return vec4f(ao, 0.0, 0.0, 1.0);
}

@fragment fn occlusion_blur_fragment(in: Screen) -> @location(0) vec4f {
  let pixel = vec2i(in.clip.xy);
  let size = vec2i(textureDimensions(scene_depth));
  let centre = 1.0 / max(textureLoad(scene_depth, pixel, 0), 1e-6);
  var total = 0.0;
  var weight = 0.0;
  for (var y = -2; y <= 2; y++) {
    for (var x = -2; x <= 2; x++) {
      let at = clamp(pixel + vec2i(x, y), vec2i(0), size - 1);
      let other = 1.0 / max(textureLoad(scene_depth, at, 0), 1e-6);
      let w = exp(-abs(other - centre) / (centre * 0.02 + 0.2));
      total += textureLoad(first, at, 0).r * w;
      weight += w;
    }
  }
  return vec4f(total / weight, 0.0, 0.0, 1.0);
}

@fragment fn motion_fragment(in: Screen) -> @location(0) vec4f {
  let size = vec2f(textureDimensions(first));
  let pixel = vec2i(in.clip.xy);
  let limit = vec2i(size) - 1;
  let centre = textureLoad(first, pixel, 0).rgb;
  let own_depth = textureLoad(scene_depth, pixel, 0);
  var velocity = textureLoad(second, pixel, 0).xy;
  if (own_depth <= 0.0) {
    let before = post.view_proj * vec4f(world_at(in.uv, 0.00002), 1.0);
    velocity = in.uv - (before.xy / before.w * vec2f(0.5, -0.5) + 0.5);
  }
  velocity *= post.look.x;
  let extent = length(velocity * size);
  if (extent < 0.75) { return vec4f(centre, 1.0); }
  velocity *= min(1.0, size.x * 0.045 / extent);
  let own_speed = length(velocity * size);
  let jitter = interleaved(in.clip.xy) - 0.5;
  var total = centre;
  var weight = 1.0;
  for (var i = 0; i < 14; i++) {
    let t = (f32(i) + 0.5 + jitter) / 14.0 - 0.5;
    let at = clamp(vec2i((in.uv + velocity * t) * size), vec2i(0), limit);
    let depth = textureLoad(scene_depth, at, 0);
    let speed = length(textureLoad(second, at, 0).xy * post.look.x * size);
    let blocked = depth > own_depth * 1.15 && speed < own_speed * 0.4;
    let w = select(1.0, 0.0, blocked);
    total += textureLoad(first, at, 0).rgb * w;
    weight += w;
  }
  return vec4f(total / weight, 1.0);
}

@fragment fn shrink_fragment(in: Screen) -> @location(0) vec4f {
  let t = 1.0 / vec2f(textureDimensions(first));
  var total = vec3f(0.0);
  let a = textureSampleLevel(first, smooth_sampler, in.uv, 0.0).rgb;
  for (var i = 0; i < 4; i++) {
    let o = vec2f(f32(i & 1) * 2.0 - 1.0, f32(i >> 1) * 2.0 - 1.0);
    total += min(textureSampleLevel(first, smooth_sampler, in.uv + o * t, 0.0).rgb, vec3f(400.0)) * 0.125;
    total += min(textureSampleLevel(first, smooth_sampler, in.uv + o * t * 2.0, 0.0).rgb, vec3f(400.0)) * 0.0625;
  }
  return vec4f(total + min(a, vec3f(400.0)) * 0.25, 1.0);
}

@fragment fn grow_fragment(in: Screen) -> @location(0) vec4f {
  let t = 1.0 / vec2f(textureDimensions(first));
  var total = textureSampleLevel(first, smooth_sampler, in.uv, 0.0).rgb * 0.25;
  for (var i = 0; i < 4; i++) {
    let o = vec2f(f32(i & 1) * 2.0 - 1.0, f32(i >> 1) * 2.0 - 1.0);
    total += textureSampleLevel(first, smooth_sampler, in.uv + o * t, 0.0).rgb * 0.0625;
    let axis = select(vec2f(0.0, o.y), vec2f(o.x, 0.0), i % 3 == 0);
    total += textureSampleLevel(first, smooth_sampler, in.uv + axis * t, 0.0).rgb * 0.125;
  }
  return vec4f(total, 1.0);
}

fn agx_curve(x: vec3f) -> vec3f {
  let x2 = x * x;
  let x4 = x2 * x2;
  return 15.5 * x4 * x2 - 40.14 * x4 * x + 31.96 * x4 - 6.868 * x2 * x + 0.4298 * x2 + 0.1191 * x - 0.00232;
}

fn film(colour: vec3f) -> vec3f {
  let into = mat3x3f(
    0.842479062253094, 0.0423282422610123, 0.0423756549057051,
    0.0784335999999992, 0.878468636469772, 0.0784336,
    0.0792237451477643, 0.0791661274605434, 0.879142973793104);
  let out = mat3x3f(
    1.19687900512017, -0.0528968517574562, -0.0529716355144438,
    -0.0980208811401368, 1.15190312990417, -0.0980434501171241,
    -0.0990297440797205, -0.0989611768448433, 1.15107367264116);
  var v = into * colour;
  v = clamp(log2(max(v, vec3f(1e-10))), vec3f(-12.47393), vec3f(4.026069));
  v = agx_curve((v + 12.47393) / 16.5);
  let luma = dot(v, vec3f(0.2126, 0.7152, 0.0722));
  v = pow(max(v, vec3f(0.0)), vec3f(1.32));
  v = max(mix(vec3f(pow(luma, 1.32)), v, 1.38), vec3f(0.0));
  return pow(clamp(out * v, vec3f(0.0), vec3f(1.0)), vec3f(2.2));
}

fn exposed(uv: vec2f) -> vec3f {
  return textureSampleLevel(first, smooth_sampler, uv, 0.0).rgb;
}

@fragment fn compose_fragment(in: Screen) -> @location(0) vec4f {
  let t = 1.0 / vec2f(textureDimensions(first));
  let centred = in.uv - 0.5;
  let shift = centred * dot(centred, centred) * 0.0016;
  var colour = vec3f(exposed(in.uv - shift).r, exposed(in.uv).g, exposed(in.uv + shift).b);
  let around = (exposed(in.uv + vec2f(t.x, 0.0)) + exposed(in.uv - vec2f(t.x, 0.0)) + exposed(in.uv + vec2f(0.0, t.y)) + exposed(in.uv - vec2f(0.0, t.y))) * 0.25;
  let limit = colour * 0.35 + 0.02;
  colour = max(colour + clamp((colour - around) * 0.28, -limit, limit), vec3f(0.0));
  let bloom = textureSampleLevel(second, smooth_sampler, in.uv, 0.0).rgb;
  colour = mix(colour, bloom / 6.0, 0.075);
  let vignette = 1.0 - 0.18 * smoothstep(0.25, 0.95, length(centred * vec2f(1.15, 1.0)) * 1.25);
  colour = film(colour * post.look.y * vignette);
  let grain = interleaved(in.clip.xy + vec2f(post.look.z * 37.0, post.look.z * 17.0)) - 0.5;
  colour = max(colour + grain * 0.0045 * sqrt(colour + 0.002), vec3f(0.0));
  return vec4f(colour, 1.0);
}
