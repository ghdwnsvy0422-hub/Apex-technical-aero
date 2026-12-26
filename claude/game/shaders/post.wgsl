struct Post {
  inverse_view_proj: mat4x4f,
  view_proj: mat4x4f,
  size: vec4f,
  look: vec4f,
  extra: vec4f,
  grade: vec4f,
  focus: vec4f,
  cut: vec4f,
  beads: vec4f,
}

const SMOOTH: u32 = 1u;
const BOUNCE: u32 = 2u;
const BLUR: u32 = 4u;
const BLOOM: u32 = 8u;
const LENS: u32 = 16u;
const GRAIN: u32 = 32u;
const FOCUS: u32 = 64u;
const ADAPT: u32 = 128u;
const GREY: f32 = 0.42;
const TOE: f32 = 1.18;
const BRIGHTEST: f32 = 60000.0;

@group(0) @binding(0) var<uniform> post: Post;
@group(0) @binding(1) var smooth_sampler: sampler;
@group(0) @binding(2) var first: texture_2d<f32>;
@group(0) @binding(3) var second: texture_2d<f32>;
@group(0) @binding(4) var scene_depth: texture_depth_2d;
@group(0) @binding(5) var earlier: texture_2d<f32>;

fn has(effect: u32) -> bool {
  return (u32(post.extra.z) & effect) != 0u;
}

fn luminance(c: vec3f) -> f32 {
  return dot(c, vec3f(0.2126, 0.7152, 0.0722));
}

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
  if (depth <= 0.00002) { return vec4f(0.0, 0.0, 0.0, 1.0); }
  let p = world_at(in.uv, depth);
  let n = decode_normal(textureLoad(first, pixel, 0).zw);
  let distance = 0.1 / depth;
  let reach = 0.95;
  let radius = clamp(reach * post.extra.x / distance, 3.0, 110.0);
  let start = fract(interleaved(in.clip.xy) + post.extra.w * 0.618034) * 6.28318;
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
  if (!has(BOUNCE) || post.extra.y >= 1.0) { return vec4f(0.0, 0.0, 0.0, ao); }
  var gathered = vec3f(0.0);
  let wide = 3.2;
  let span = clamp(wide * post.extra.x / distance, 6.0, 260.0);
  let ring = span * distance / post.extra.x;
  let most = 5.0 / post.look.y;
  for (var i = 0; i < 14; i++) {
    let t = (f32(i) + 0.5) / 14.0;
    let angle = start + 1.7 + f32(i) * 2.399963;
    let at = pixel + vec2i(vec2f(cos(angle), sin(angle)) * span * t);
    if (any(at < vec2i(0)) || any(at >= size)) { continue; }
    let other = textureLoad(scene_depth, at, 0);
    if (other <= 0.00002) { continue; }
    let uv = (vec2f(at) + 0.5) / vec2f(size);
    let v = world_at(uv, other) - p;
    let square = dot(v, v) + 0.02;
    let direction = v / sqrt(square);
    let thin = textureLoad(first, at, 0);
    let facing = max(dot(direction, n), 0.0) * max(dot(-direction, decode_normal(thin.zw)), 0.0);
    if (facing <= 0.0) { continue; }
    let area = 6.28318 * t * ring * ring / 14.0;
    let seen = textureSampleLevel(earlier, smooth_sampler, uv - thin.xy, 0.0).rgb;
    let bright = luminance(seen);
    gathered += seen * min(1.0, most / max(bright, 1e-4)) * min(facing * area / square, 0.5) / 3.14159;
  }
  return vec4f(gathered, ao);
}

const ASIDE = vec4f(0.0, 0.0, 0.0, -1.0);

fn pixel_of(place: vec2f) -> vec2u {
  return vec2u(floor(place));
}

fn woven(pixel: vec2u, time: f32) -> f32 {
  let a = pixel.x ^ pixel.y;
  let order = ((a & 1u) << 3u) | ((pixel.y & 1u) << 2u) | (a & 2u) | ((pixel.y >> 1u) & 1u);
  return f32((order + u32(max(time, 0.0)) * 5u) % 16u);
}

@fragment fn puddle_fragment(in: Screen) -> @location(0) vec4f {
  let size = vec2i(textureDimensions(scene_depth));
  let pixel = vec2i(in.uv * vec2f(size));
  let depth = textureLoad(scene_depth, pixel, 0);
  if (depth <= 0.00002) { return ASIDE; }
  let n = decode_normal(textureLoad(first, pixel, 0).zw);
  if (n.y < 0.90) { return ASIDE; }
  let p = world_at(in.uv, depth);
  let eye = world_at(in.uv, 1.0);
  let v = normalize(p - eye);
  let turn = woven(pixel_of(in.clip.xy), post.extra.w);
  let phase = (turn + 0.5) / 16.0;
  let sway = (fract((turn + 0.5) * vec2f(0.7548777, 0.5698403)) - 0.5) * 0.045;
  let mirror = reflect(v, n);
  let swayed = reflect(v, normalize(n + vec3f(sway.x, 0.0, sway.y)));
  let r = normalize(vec3f(swayed.x, max(swayed.y, max(mirror.y * 0.4, 0.004)), swayed.z));
  var before = 0.0;
  var reach = 0.10;
  var found = -1.0;
  var passed = vec2f(-1.0);
  let count = 28;
  for (var i = 0; i < count; i++) {
    let along = (reach + phase * 0.35 * reach) * (1.0 + 0.004 * distance(p, eye));
    let at = post.view_proj * vec4f(p + r * along, 1.0);
    if (at.w <= 0.05) { break; }
    let uv = at.xy / at.w * vec2f(0.5, -0.5) + 0.5;
    if (any(uv < vec2f(0.0)) || any(uv > vec2f(1.0))) { break; }
    let other = textureLoad(scene_depth, vec2i(uv * vec2f(size)), 0);
    let behind = at.w - 0.1 / max(other, 1e-6);
    if (behind > 0.02 && behind < max((along - before) * 1.6 + 0.25, 1.8)) {
      found = along;
      break;
    }
    if (behind > 0.02 && passed.y < 0.0) { passed = vec2f(before, along); }
    before = along;
    reach *= 1.32;
  }
  if (found < 0.0 && passed.y > 0.0) {
    before = passed.x;
    found = passed.y;
  }
  if (found < 0.0) { return vec4f(0.0); }
  var low = before;
  var high = found;
  for (var i = 0; i < 7; i++) {
    let middle = (low + high) * 0.5;
    let at = post.view_proj * vec4f(p + r * middle, 1.0);
    let other = textureLoad(scene_depth, vec2i((at.xy / at.w * vec2f(0.5, -0.5) + 0.5) * vec2f(size)), 0);
    if (at.w > 0.1 / max(other, 1e-6)) { high = middle; } else { low = middle; }
  }
  let at = post.view_proj * vec4f(p + r * high, 1.0);
  let uv = at.xy / at.w * vec2f(0.5, -0.5) + 0.5;
  let edge = min(min(uv.x, 1.0 - uv.x), min(uv.y, 1.0 - uv.y));
  if (edge < 0.06 * phase) { return vec4f(0.0); }
  let moved = textureLoad(first, vec2i(uv * vec2f(size)), 0).xy;
  let seen = textureSampleLevel(earlier, smooth_sampler, uv - moved, 0.0).rgb;
  let bright = luminance(seen) * post.look.y;
  return vec4f(seen * min(1.0, 1.4 / max(bright, 1e-4)), 1.0);
}

@fragment fn pour_fragment(in: Screen) -> @location(0) vec4f {
  let size = vec2i(textureDimensions(first));
  let place = in.clip.xy * 0.5 - 0.5;
  let base = vec2i(floor(place));
  let part = place - floor(place);
  var colour = vec3f(0.0);
  var bright = 0.0;
  var cover = 0.0;
  var weight = 0.0;
  for (var y = -1; y <= 2; y++) {
    for (var x = -1; x <= 2; x++) {
      let seen = textureLoad(first, clamp(base + vec2i(x, y), vec2i(0), size - 1), 0);
      if (seen.a < 0.0) { continue; }
      let away = abs(vec2f(f32(x), f32(y)) - part);
      let w = max(2.2 - away.x, 0.0) * max(2.2 - away.y, 0.0);
      let calm = w / (1.0 + luminance(seen.rgb) * post.look.y * 4.0);
      colour += seen.rgb * calm;
      bright += seen.a * calm;
      cover += seen.a * w;
      weight += w;
    }
  }
  if (weight <= 0.0 || cover <= 0.0) { discard; }
  return vec4f(colour / bright, 1.0 - cover / weight);
}

@fragment fn occlusion_blur_fragment(in: Screen) -> @location(0) vec4f {
  let pixel = vec2i(in.clip.xy);
  let size = vec2i(textureDimensions(scene_depth));
  let centre = 1.0 / max(textureLoad(scene_depth, pixel, 0), 1e-6);
  var total = vec4f(0.0);
  var weight = 0.0;
  for (var y = -2; y <= 2; y++) {
    for (var x = -2; x <= 2; x++) {
      let at = clamp(pixel + vec2i(x, y), vec2i(0), size - 1);
      let other = 1.0 / max(textureLoad(scene_depth, at, 0), 1e-6);
      let w = exp(-abs(other - centre) / (centre * 0.02 + 0.2));
      total += textureLoad(first, at, 0) * w;
      weight += w;
    }
  }
  return total / weight;
}

fn sky_motion(uv: vec2f) -> vec2f {
  let before = post.view_proj * vec4f(world_at(uv, 0.00002), 1.0);
  return uv - post.size.zw - (before.xy / before.w * vec2f(0.5, -0.5) + 0.5);
}

fn squeeze(c: vec3f) -> vec3f {
  let e = min(c, vec3f(BRIGHTEST)) * post.look.y;
  let s = e / (1.0 + luminance(e));
  return vec3f(dot(s, vec3f(0.25, 0.5, 0.25)), dot(s, vec3f(0.5, 0.0, -0.5)), dot(s, vec3f(-0.25, 0.5, -0.25)));
}

fn release(c: vec3f) -> vec3f {
  let s = max(vec3f(c.x + c.y - c.z, c.x + c.z, c.x - c.y - c.z), vec3f(0.0));
  return s / max(1.0 - luminance(s), 0.002) / post.look.y;
}

fn crisp(source: texture_2d<f32>, uv: vec2f) -> vec3f {
  let size = vec2f(textureDimensions(source));
  let place = uv * size;
  let centre = floor(place - 0.5) + 0.5;
  let f = place - centre;
  let w0 = f * (-0.5 + f * (1.0 - 0.5 * f));
  let w1 = 1.0 + f * f * (-2.5 + 1.5 * f);
  let w2 = f * (0.5 + f * (2.0 - 1.5 * f));
  let w3 = f * f * (-0.5 + 0.5 * f);
  let w12 = w1 + w2;
  let p0 = (centre - 1.0) / size;
  let p12 = (centre + w2 / w12) / size;
  let p3 = (centre + 2.0) / size;
  var total = textureSampleLevel(source, smooth_sampler, p12, 0.0).rgb * w12.x * w12.y;
  total += textureSampleLevel(source, smooth_sampler, vec2f(p0.x, p12.y), 0.0).rgb * w0.x * w12.y;
  total += textureSampleLevel(source, smooth_sampler, vec2f(p3.x, p12.y), 0.0).rgb * w3.x * w12.y;
  total += textureSampleLevel(source, smooth_sampler, vec2f(p12.x, p0.y), 0.0).rgb * w12.x * w0.y;
  total += textureSampleLevel(source, smooth_sampler, vec2f(p12.x, p3.y), 0.0).rgb * w12.x * w3.y;
  let weight = w12.x * w12.y + (w0.x + w3.x) * w12.y + w12.x * (w0.y + w3.y);
  return max(total / weight, vec3f(0.0));
}

@fragment fn steady_fragment(in: Screen) -> @location(0) vec4f {
  let pixel = vec2i(in.clip.xy);
  let limit = vec2i(textureDimensions(first)) - 1;
  let own = min(textureLoad(first, pixel, 0).rgb, vec3f(BRIGHTEST));
  if (!has(SMOOTH) || post.extra.y >= 1.0) { return vec4f(own, 1.0); }
  var mean = vec3f(0.0);
  var square = vec3f(0.0);
  var nearest = -1.0;
  var place = pixel;
  for (var y = -1; y <= 1; y++) {
    for (var x = -1; x <= 1; x++) {
      let at = clamp(pixel + vec2i(x, y), vec2i(0), limit);
      let c = squeeze(textureLoad(first, at, 0).rgb);
      mean += c / 9.0;
      square += c * c / 9.0;
      let depth = textureLoad(scene_depth, at, 0);
      if (depth > nearest) { nearest = depth; place = at; }
    }
  }
  var velocity = textureLoad(second, place, 0).xy;
  if (nearest <= 0.0) { velocity = sky_motion(in.uv); }
  let uv = in.uv - velocity;
  if (any(uv < vec2f(0.0)) || any(uv > vec2f(1.0))) { return vec4f(own, 1.0); }
  let spread = sqrt(max(square - mean * mean, vec3f(0.0))) * 1.25 + vec3f(0.0015);
  let before = squeeze(crisp(earlier, uv));
  let offset = before - mean;
  let over = max(max(abs(offset.x) / spread.x, abs(offset.y) / spread.y), abs(offset.z) / spread.z);
  let kept = mean + offset / max(over, 1.0);
  let speed = length(velocity * vec2f(textureDimensions(first)));
  let share = max(post.extra.y, mix(0.10, 0.22, smoothstep(4.0, 40.0, speed)));
  return vec4f(release(mix(kept, squeeze(own), share)), 1.0);
}

fn confusion(depth: f32) -> f32 {
  let distance = 0.1 / max(depth, 1e-6);
  return min(post.focus.y * abs(distance - post.focus.x) / distance, 14.0) * f32(textureDimensions(first).y) / 1080.0;
}

fn shimmer(pixel: vec2i, uv: vec2f) -> vec2f {
  if (!has(LENS) || post.grade.z <= 0.0) { return vec2f(0.0); }
  let depth = textureLoad(scene_depth, pixel, 0);
  if (depth <= 0.0) { return vec2f(0.0); }
  let far = smoothstep(160.0, 520.0, 0.1 / depth) * post.grade.z;
  let t = post.grade.w;
  let rows = uv.y * 900.0;
  let wave = sin(rows * 0.16 - t * 9.0 + sin(uv.x * 40.0 + t * 3.0) * 2.0) + sin(rows * 0.29 - t * 13.0 + uv.x * 60.0) * 0.6;
  return clamp(vec2f(wave * 0.5, wave) * far, vec2f(-1.0), vec2f(1.0)) * 0.55 / 900.0;
}

@fragment fn focus_fragment(in: Screen) -> @location(0) vec4f {
  let pixel = vec2i(in.clip.xy);
  let centre = textureSampleLevel(first, smooth_sampler, in.uv + shimmer(pixel, in.uv), 0.0).rgb;
  if (!has(FOCUS) || post.focus.y <= 0.0) { return vec4f(centre, 1.0); }
  let limit = vec2i(textureDimensions(first)) - 1;
  let own_depth = textureLoad(scene_depth, pixel, 0);
  let own = confusion(own_depth);
  let widest = 14.0 * f32(limit.y) / 1080.0;
  var reach = own;
  for (var i = 0; i < 12; i++) {
    let angle = f32(i) * 2.399963;
    let r = sqrt((f32(i) + 0.5) / 12.0) * widest;
    let depth = textureLoad(scene_depth, clamp(pixel + vec2i(round(vec2f(cos(angle), sin(angle)) * r)), vec2i(0), limit), 0);
    if (depth >= own_depth) { reach = max(reach, min(confusion(depth), widest)); }
  }
  if (reach < 0.75) { return vec4f(centre, 1.0); }
  let start = interleaved(in.clip.xy) * 6.28318 / 7.0;
  var total = centre;
  var weight = 1.0;
  for (var i = 0; i < 64; i++) {
    let r = sqrt((f32(i) + 0.5) / 64.0) * max(reach, 1.5);
    let angle = start + f32(i) * 2.399963;
    let at = clamp(pixel + vec2i(round(vec2f(cos(angle), sin(angle)) * r)), vec2i(0), limit);
    let depth = textureLoad(scene_depth, at, 0);
    var spread = confusion(depth);
    if (depth < own_depth) { spread = min(spread, own * 1.5); }
    let w = smoothstep(r - 1.0, r + 0.5, spread);
    total += min(textureLoad(first, at, 0).rgb, vec3f(12.0 / post.look.y)) * w;
    weight += w;
  }
  return vec4f(total / weight, 1.0);
}

@fragment fn adapt_fragment(in: Screen) -> @location(0) vec4f {
  var total = 0.0;
  var weight = 0.0;
  for (var y = 0; y < 8; y++) {
    for (var x = 0; x < 8; x++) {
      let uv = vec2f(f32(x) + 0.5, f32(y) + 0.5) / 8.0;
      let w = exp(-dot((uv - vec2f(0.5, 0.6)) * vec2f(1.6, 2.6), (uv - vec2f(0.5, 0.6)) * vec2f(1.6, 2.6)));
      total += log2(max(luminance(textureSampleLevel(first, smooth_sampler, uv, 0.0).rgb) * post.look.y, 1e-4)) * w;
      weight += w;
    }
  }
  let now = total / weight;
  let before = textureLoad(second, vec2i(0), 0).r;
  return vec4f(select(mix(before, now, post.focus.z), now, post.extra.y >= 1.0), 0.0, 0.0, 1.0);
}

@fragment fn motion_fragment(in: Screen) -> @location(0) vec4f {
  let size = vec2f(textureDimensions(first));
  let pixel = vec2i(in.clip.xy);
  let limit = vec2i(size) - 1;
  let centre = textureLoad(first, pixel, 0).rgb;
  let own_depth = textureLoad(scene_depth, pixel, 0);
  var velocity = textureLoad(second, pixel, 0).xy;
  if (!has(BLUR)) { return vec4f(centre, 1.0); }
  if (own_depth <= 0.0) { velocity = sky_motion(in.uv); }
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

fn contrast(colour: vec3f, middle: f32, strength: f32) -> vec3f {
  return middle * pow(max(colour, vec3f(1e-5)) / middle, vec3f(strength));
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
  let steep = mix(TOE, 1.32, smoothstep(0.0, 0.42, luma));
  v = pow(max(v, vec3f(0.0)), vec3f(steep));
  v = max(mix(vec3f(pow(max(luma, 0.0), steep)), v, mix(0.92, 1.38, smoothstep(0.04, 0.34, luma))), vec3f(0.0));
  return pow(clamp(out * v, vec3f(0.0), vec3f(1.0)), vec3f(2.2));
}

fn chance(p: vec2f) -> f32 {
  let q = fract(p * vec2f(0.1031, 0.1137) + 0.17);
  let r = q + dot(q, q.yx + 33.33);
  return fract((r.x + r.y) * r.x);
}

fn lens_drops(p: vec2f, amount: f32) -> vec4f {
  var total = vec4f(0.0);
  for (var k = 0; k < 3; k++) {
    let layer = f32(k);
    let q = p * (5.0 + layer * 5.5) + layer * vec2f(13.7, 7.9);
    let cell = floor(q);
    let life = post.beads.y * (0.16 + 0.05 * layer) + chance(cell + 7.0) * 9.0;
    let beat = floor(life);
    let age = fract(life);
    let key = cell + beat * vec2f(1.37, 2.11) + layer * 19.0;
    if (chance(key) > amount * 0.42) { continue; }
    let big = chance(key + 3.0);
    let size = mix(0.05, 0.15, big * big);
    let place = vec2f(chance(key + 5.0), chance(key + 9.0)) * 0.56 + 0.22;
    let away = (fract(q) - place) * vec2f(1.0, mix(0.70, 0.95, chance(key + 11.0))) / size;
    let turn = atan2(away.y, away.x) + chance(key + 13.0) * 6.2831853;
    let r = length(away) * (1.0 + 0.10 * sin(turn * 2.0) + 0.07 * sin(turn * 3.0 + 1.7));
    let body = smoothstep(1.0, 0.58, r) * smoothstep(0.0, 0.03, age) * smoothstep(1.0, 0.55, age);
    let dome = r * r;
    total = mix(total, vec4f(-away * (0.35 + 0.65 * r) * 0.055, away.y * 0.24 * dome + 0.03, 0.92), body);
  }
  return total;
}

fn visor_drops(p: vec2f, amount: f32) -> vec4f {
  var total = vec4f(0.0);
  let centre = p + vec2f(0.0, 0.06);
  let far = max(length(centre), 0.02);
  let outward = centre / far;
  let speed = clamp(post.beads.z / 70.0, 0.0, 1.0);
  let reach = smoothstep(0.10, 0.34, far) * smoothstep(0.22, 0.04, p.y);
  if (reach <= 0.0) { return total; }
  for (var k = 0; k < 3; k++) {
    let layer = f32(k);
    let q = p * (7.0 + layer * 7.0) + layer * vec2f(11.3, 5.9);
    let cell = floor(q);
    let life = post.beads.y * (0.12 + 0.16 * speed) * (1.0 + 0.3 * layer) + chance(cell + 21.0) * 9.0;
    let beat = floor(life);
    let age = fract(life);
    let key = cell + beat * vec2f(1.73, 2.39) + layer * 17.0;
    if (chance(key) > amount * 0.62) { continue; }
    let size = mix(0.05, 0.20, pow(chance(key + 3.0), 2.0));
    let slide = outward * speed * smoothstep(0.45, 1.0, age) * 0.22;
    let place = vec2f(chance(key + 5.0), chance(key + 9.0)) * 0.44 + 0.28 + slide;
    let off = fract(q) - place;
    let along = dot(off, outward);
    let across = dot(off, vec2f(-outward.y, outward.x));
    let wander = 1.0 + 0.16 * sin(atan2(across, along) * 3.0 + chance(key + 13.0) * 6.2831853);
    let bead = vec2f(along * mix(1.0, 0.72, speed), across) / size * wander;
    let r = length(bead);
    let shown = smoothstep(0.0, 0.04, age) * smoothstep(1.0, 0.80, age) * reach;
    let body = smoothstep(1.0, 0.55, r) * shown;
    let trail = smoothstep(0.34, 0.0, abs(across) / size) * smoothstep(0.0, size, -along) * smoothstep(length(slide) + size * 2.0, 0.0, -along) * step(0.01, length(slide)) * shown;
    let light = -off.y / size;
    total = mix(total, vec4f(-off / size * (0.4 + 0.6 * r) * 0.060, -light * 0.34 * r * r + 0.03, 0.92), body);
    total = mix(total, vec4f(vec2f(-outward.y, outward.x) * across / size * 0.024, 0.03, 0.7), trail * (1.0 - body));
  }
  return total;
}

fn exposed(uv: vec2f) -> vec3f {
  return textureSampleLevel(first, smooth_sampler, uv, 0.0).rgb;
}

fn blurred(uv: vec2f) -> vec3f {
  let t = vec2f(9.0, 16.0) / 1000.0;
  var total = vec3f(0.0);
  for (var k = 0; k < 8; k++) {
    let turn = f32(k) * 0.7854;
    total += textureSampleLevel(second, smooth_sampler, uv + vec2f(cos(turn), sin(turn)) * t * select(1.0, 2.0, k % 2 == 1), 0.0).rgb;
  }
  return total / 48.0 * post.look.y;
}

fn ghosts(uv: vec2f) -> vec3f {
  let across = 0.5 - uv;
  var total = vec3f(0.0);
  let tints = array<vec3f, 4>(vec3f(0.9, 0.55, 0.3), vec3f(0.35, 0.7, 0.9), vec3f(0.5, 0.85, 0.45), vec3f(0.8, 0.5, 0.9));
  let reach = array<f32, 4>(0.45, 0.8, 1.35, 1.75);
  for (var i = 0; i < 4; i++) {
    let at = uv + across * reach[i];
    let edge = smoothstep(0.75, 0.2, length(at - 0.5));
    let c = blurred(at);
    total += max(c - 7.0, vec3f(0.0)) * tints[i] * edge;
  }
  let ring = uv + normalize(across + 1e-5) * 0.42;
  let halo = blurred(ring);
  total += max(halo - 8.0, vec3f(0.0)) * vec3f(0.7, 0.8, 1.0) * smoothstep(0.7, 0.3, length(ring - 0.5)) * 0.6;
  return min(total * 0.006, vec3f(0.06)) / post.look.y;
}

@fragment fn compose_fragment(in: Screen) -> @location(0) vec4f {
  let t = 1.0 / vec2f(textureDimensions(first));
  let centred = in.uv - 0.5;
  let stretched = fwidth(in.uv.x) * f32(textureDimensions(first).x) < 0.97;
  let sides = array(exposed(in.uv + vec2f(t.x, 0.0)), exposed(in.uv - vec2f(t.x, 0.0)), exposed(in.uv + vec2f(0.0, t.y)), exposed(in.uv - vec2f(0.0, t.y)));
  let around = (sides[0] + sides[1] + sides[2] + sides[3]) * 0.25;
  var colour = exposed(in.uv);
  let shift = select(vec2f(0.0), centred * dot(centred, centred) * 0.0016, has(LENS));
  if (stretched) {
    let low = min(colour, min(min(sides[0], sides[1]), min(sides[2], sides[3])));
    let high = max(colour, max(max(sides[0], sides[1]), max(sides[2], sides[3])));
    colour = clamp(vec3f(crisp(first, in.uv - shift).r, crisp(first, in.uv).g, crisp(first, in.uv + shift).b), low, high);
  } else if (has(LENS)) {
    colour = vec3f(exposed(in.uv - shift).r, colour.g, exposed(in.uv + shift).b);
  }
  var glint = 0.0;
  if (post.beads.x > 0.02) {
    let wide = f32(textureDimensions(first).x) / f32(textureDimensions(first).y);
    let p = centred * vec2f(wide, 1.0);
    var bead = vec4f(0.0);
    if (post.beads.w > 0.5) { bead = visor_drops(p, post.beads.x); } else { bead = lens_drops(p, post.beads.x); }
    if (bead.w > 0.001) {
      let through = clamp(in.uv + bead.xy / vec2f(wide, 1.0), vec2f(0.0), vec2f(1.0));
      let sharp = exposed(through);
      let seen = select(sharp, mix(sharp, textureSampleLevel(second, smooth_sampler, through, 0.0).rgb / 6.0, 0.22), has(BLOOM));
      colour = mix(colour, seen, bead.w);
    }
    glint = bead.z;
  }
  if (post.cut.y > 0.0) {
    let push = centred * post.cut.y * 0.028;
    colour = vec3f(exposed(in.uv - push).r, colour.g, exposed(in.uv + push).b);
  }
  let limit = select(colour * 0.35 + 0.02, vec3f(0.0), glint != 0.0);
  colour = max(colour + clamp((colour - around) * select(select(0.28, 0.42, has(SMOOTH)), 0.75, stretched), -limit, limit), vec3f(0.0));
  colour *= clamp(1.0 + glint, 0.4, 1.6);
  if (has(BLOOM)) {
    let bloom = textureSampleLevel(second, smooth_sampler, in.uv, 0.0).rgb;
    colour = mix(colour, bloom / 6.0, 0.075);
  }
  if (has(LENS)) {
    if (post.look.w > 0.0) { colour += ghosts(in.uv) * post.look.w; }
    colour *= 1.0 - 0.18 * smoothstep(0.25, 0.95, length(centred * vec2f(1.15, 1.0)) * 1.25);
  }
  var gain = post.look.y;
  if (has(ADAPT) && post.focus.w <= 0.0) { gain *= pow(clamp(GREY / exp2(textureLoad(earlier, vec2i(0), 0).r), 0.2, 5.0), 0.55); }
  colour = film(colour * gain);
  colour = mix(vec3f(luminance(colour)), colour, post.grade.y);
  colour = select(contrast(colour, 0.18, post.grade.x), max(mix(vec3f(0.18), colour, post.grade.x), vec3f(0.0)), colour > vec3f(0.18));
  if (post.cut.w > 0.0) {
    let shade = luminance(colour);
    let stark = mix(vec3f(shade), colour, 0.35) * vec3f(0.94, 0.99, 1.08);
    colour = mix(colour, contrast(stark, 0.18, 1.28), post.cut.w);
  }
  if (post.cut.w < 0.0) {
    let bold = mix(vec3f(luminance(colour)), colour, 1.05);
    colour = mix(colour, contrast(bold, 0.20, 1.13), -post.cut.w);
  }
  let struck = min(colour * (1.0 + 14.0 * post.cut.x), vec3f(1.0));
  colour = mix(struck, vec3f(1.0), post.cut.x * post.cut.x) * (1.0 - post.cut.z);
  if (has(GRAIN)) {
    let grain = interleaved(in.clip.xy + vec2f(post.look.z * 37.0, post.look.z * 17.0)) - 0.5;
    colour = max(colour + grain * 0.0045 * sqrt(colour + 0.002), vec3f(0.0));
  }
  return vec4f(colour, 1.0);
}
