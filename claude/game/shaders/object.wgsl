struct Object {
  model: mat4x4f,
  previous: mat4x4f,
  params: vec4f,
}

@group(1) @binding(0) var<uniform> object: Object;

struct ObjectIn {
  @location(0) pos: vec3f,
  @location(1) normal: vec3f,
  @location(2) uv: vec2f,
  @location(3) material: u32,
}

struct ObjectOut {
  @builtin(position) clip: vec4f,
  @location(0) world: vec3f,
  @location(1) @interpolate(perspective, centroid) normal: vec3f,
  @location(2) local: vec3f,
  @location(3) local_normal: vec3f,
  @location(4) uv: vec2f,
  @location(5) @interpolate(flat) material: u32,
  @location(6) now: vec4f,
  @location(7) before: vec4f,
  @location(8) @interpolate(perspective, centroid) cover: vec3f,
}

@vertex fn object_vertex(in: ObjectIn) -> ObjectOut {
  var out: ObjectOut;
  let world = object.model * vec4f(in.pos, 1.0);
  out.world = world.xyz;
  out.normal = (object.model * vec4f(in.normal, 0.0)).xyz;
  out.local = in.pos;
  out.local_normal = in.normal;
  out.uv = in.uv;
  out.material = in.material & 255u;
  out.cover = vec3f(f32((in.material >> 8u) & 255u), f32((in.material >> 16u) & 255u), f32(in.material >> 24u)) / 255.0;
  out.clip = frame.view_proj * world;
  out.now = out.clip;
  out.before = frame.previous_view_proj * (object.previous * vec4f(in.pos, 1.0));
  return out;
}

fn decal(uv: vec2f, cell: vec4f) -> f32 {
  let size = vec2f(textureDimensions(decals));
  let inside = step(vec2f(0.0), uv) * step(uv, vec2f(1.0));
  let at = (cell.xy + clamp(uv, vec2f(0.0), vec2f(1.0)) * cell.zw) / size;
  return textureSample(decals, clamped, at).r * inside.x * inside.y;
}

fn row_cell(row: f32, x: f32, width: f32) -> vec4f {
  return vec4f(x, row * 128.0, width, 128.0);
}

fn planar(local: vec3f, normal: vec3f) -> vec2f {
  let n = abs(normal);
  if (n.y > n.x && n.y > n.z) { return local.xz; }
  if (n.x > n.z) { return local.zy; }
  return local.xy;
}

fn carbon(s: ptr<function, Surface>, local: vec3f, normal: vec3f, gloss: f32) {
  let uv = planar(local, normal) * 230.0;
  let footprint = max(length(fwidth(uv)), 1e-4);
  let visible = 1.0 - smoothstep(0.25, 0.9, footprint);
  let cell = floor(uv);
  let over = step(1.5, (cell.x + cell.y) - 4.0 * floor((cell.x + cell.y) / 4.0));
  let f = fract(uv);
  let bulge = mix(sin(f.x * PI), sin(f.y * PI), over);
  (*s).albedo = vec3f(0.011, 0.0115, 0.0125) * mix(1.0, mix(0.55, 1.7, over) * (0.6 + 0.5 * bulge), visible);
  (*s).roughness = mix(0.42, mix(0.30, 0.50, over), visible);
  (*s).coat = gloss;
}

const HEADER: u32 = 13u;

fn paint_slot(slot: u32) -> vec4f {
  return paint[u32(object.params.w + 0.5) * HEADER + slot];
}

fn word(uv: vec2f, cell: vec4f, metres: f32, pw: f32) -> f32 {
  if (any(uv < vec2f(0.0)) || any(uv > vec2f(1.0))) { return 0.0; }
  let at = (cell.xy + uv * cell.zw) / vec2f(textureDimensions(words));
  let density = cell.w / metres * pw;
  let ink = textureSampleLevel(words, clamped, at, max(log2(density), 0.0)).r;
  let edge = clamp(density * 0.5, 0.06, 0.5);
  return smoothstep(0.5 - edge, 0.5 + edge, ink);
}

fn seam(d: f32, along: f32, inside: f32, pw: f32) -> vec2f {
  let width = max(0.0011, pw * 0.5);
  let line = (1.0 - smoothstep(width * 0.6, width * 1.4, abs(d))) * min(0.0011 / width, 1.0) * inside;
  let cell = vec2f(d - 0.013, (fract(along / 0.105) - 0.5) * 0.105);
  let near = 1.0 - smoothstep(0.0012, 0.0030, pw);
  let bolt = (1.0 - smoothstep(0.0040, 0.0044 + pw, length(cell))) * inside * near;
  return vec2f(line, bolt);
}

fn seams(p: vec3f, pw: f32) -> vec2f {
  let x = abs(p.x);
  var total = seam(p.z + 2.030, atan2(p.x, p.y - 0.34) * 0.14, 1.0, pw);
  total = max(total, seam(p.z + 1.020 - x * 0.12, p.y * 0.8 + x, step(p.y, 0.60) * step(x, 0.36), pw));
  total = max(total, seam(0.330 - p.z, p.y, step(0.60, p.y) * step(x, 0.20), pw));
  total = max(total, seam(p.z - 0.905, x + p.y * 0.5, step(p.z, 1.1), pw));
  total = max(total, seam(x - 0.205 + p.z * 0.045, p.z, step(0.33, p.z) * step(p.z, 1.45) * step(0.30, p.y), pw));
  return total;
}

fn livery(s: ptr<function, Surface>, p: vec3f, n: vec3f, sculpted: bool) {
  let head = paint_slot(0u);
  let info = paint_slot(1u);
  let more = paint_slot(2u);
  let spread = fwidth(p);
  let pw = max(length(spread), 0.0002);
  var part = 0.0;
  if (!sculpted) {
    if (p.z < -2.2) { part = 1.0; }
    if (p.z > 1.79 && p.y > 0.5 && (abs(p.x) > 0.03 || p.z > 1.962)) { part = 2.0; }
  }
  var colour = head.rgb;
  var metal = head.w;
  let first = u32(info.y);
  for (var i = 0u; i < u32(info.z); i++) {
    let at = first + i * 5u;
    let limits = paint[at + 2u];
    if (limits.z < 2.5 && limits.z != part) { continue; }
    let plane = paint[at + 1u];
    let box = paint[at + 3u];
    let tail = paint[at + 4u];
    let x = select(abs(p.x), p.x, limits.w > 0.5);
    var d = dot(vec3f(x, p.y, p.z), plane.xyz);
    var high = limits.y;
    if (plane.w > 0.0) {
      d = length(p.zy - tail.zw);
      high = plane.w;
    }
    let soft = pw * 0.5;
    let cover = band(d, limits.x, high, soft) * band(x, box.x, box.y, soft) * band(p.y, box.z, box.w, soft) * band(p.z, tail.x, tail.y, soft);
    let ink = paint[at];
    colour = mix(colour, ink.rgb, cover);
    metal = mix(metal, ink.w, cover);
  }
  if (sculpted && p.y > 0.668 && p.z < 0.19 && p.z > -1.1 && (abs(p.x) > 0.2 || p.z < 0.03)) {
    colour = paint_slot(3u).rgb;
    metal = 0.0;
  }
  let stamps = u32(info.w);
  for (var i = 0u; i < u32(more.x); i++) {
    let at = stamps + i * 5u;
    let ink = paint[at];
    let place = paint[at + 1u];
    let turn = paint[at + 2u];
    let depth = paint[at + 3u];
    var q = vec2f(0.0);
    var facing = 0.0;
    if (ink.w < 0.5) {
      let hand = select(sign(p.x), sign(n.x), part == 2.0);
      q = vec2f((place.x - p.z) * hand, p.y - place.y);
      facing = step(0.10, n.x * hand);
      let slope = -turn.y * hand;
      q = vec2f(q.x * turn.x + q.y * slope, q.y * turn.x - q.x * slope);
    } else if (ink.w < 1.5) {
      q = vec2f(place.x - p.x, p.z - place.y);
      facing = step(0.35, n.y);
    } else {
      q = vec2f((place.x - p.x) * -sign(n.z), p.y - place.y);
      facing = step(0.15, abs(n.z));
    }
    if (facing < 0.5 || abs(q.x) > place.z || abs(q.y) > place.w) { continue; }
    let x = abs(p.x);
    if (x < turn.z || x > turn.w || p.z < depth.x || p.z > depth.y) { continue; }
    let uv = vec2f(q.x / place.z, -q.y / place.w) * 0.5 + 0.5;
    let cover = word(uv, paint[at + 4u], place.w * 2.0, pw);
    colour = mix(colour, ink.rgb, cover);
    metal *= 1.0 - cover;
  }
  let flake = hash21(floor(planar(p, n) * 1700.0));
  let flake_near = 1.0 - smoothstep(0.0004, 0.0016, pw);
  colour *= 1.0 + min(metal * 1.4, 1.0) * flake_near * (flake * flake * 1.1 - 0.35);
  (*s).albedo = colour;
  (*s).metallic = metal;
  (*s).roughness = mix(0.52, 0.36, info.x);
  (*s).coat = info.x;
  if (sculpted) {
    let joints = seams(p, pw);
    (*s).albedo = mix((*s).albedo, vec3f(0.006), joints.x);
    (*s).albedo = mix((*s).albedo, vec3f(0.10), joints.y);
    (*s).metallic = mix((*s).metallic, 1.0, joints.y);
    (*s).coat *= 1.0 - max(joints.x, joints.y);
  }
}

fn board_palette(kind: f32) -> array<vec3f, 2> {
  let k = i32(kind) % 10;
  switch (k) {
    case 0: { return array<vec3f, 2>(vec3f(0.55, 0.030, 0.012), vec3f(0.78)); }
    case 1: { return array<vec3f, 2>(vec3f(0.72, 0.72, 0.70), vec3f(0.010, 0.045, 0.22)); }
    case 2: { return array<vec3f, 2>(vec3f(0.008, 0.040, 0.20), vec3f(0.80)); }
    case 3: { return array<vec3f, 2>(vec3f(0.014), vec3f(0.80, 0.42, 0.010)); }
    case 4: { return array<vec3f, 2>(vec3f(0.010, 0.17, 0.13), vec3f(0.78)); }
    case 5: { return array<vec3f, 2>(vec3f(0.74, 0.46, 0.012), vec3f(0.014)); }
    case 6: { return array<vec3f, 2>(vec3f(0.72), vec3f(0.55, 0.02, 0.012)); }
    case 7: { return array<vec3f, 2>(vec3f(0.018, 0.020, 0.024), vec3f(0.75)); }
    case 8: { return array<vec3f, 2>(vec3f(0.02, 0.17, 0.48), vec3f(0.80)); }
    default: { return array<vec3f, 2>(vec3f(0.62, 0.62, 0.60), vec3f(0.015)); }
  }
}

fn shirt_colour(pick: f32, value: f32) -> vec3f {
  let k = i32(pick * 16.0);
  var colour = vec3f(0.56, 0.56, 0.55);
  if (k == 0 || k == 1 || k == 2) { colour = vec3f(0.018, 0.019, 0.022); }
  else if (k == 3 || k == 4) { colour = vec3f(0.012, 0.022, 0.075); }
  else if (k == 5 || k == 6) { colour = vec3f(0.42, 0.022, 0.014); }
  else if (k == 7) { colour = vec3f(0.17, 0.175, 0.18); }
  else if (k == 8) { colour = vec3f(0.05, 0.10, 0.20); }
  else if (k == 9) { colour = vec3f(0.55, 0.25, 0.02); }
  else if (k == 10) { colour = vec3f(0.035, 0.075, 0.035); }
  else if (k == 11) { colour = vec3f(0.32, 0.26, 0.19); }
  else if (k == 12) { colour = vec3f(0.09, 0.22, 0.42); }
  return colour * mix(0.65, 1.1, value);
}

fn stains(world: vec3f, height: f32) -> f32 {
  let streak = noise(vec2f((world.x + world.z) * 2.6, world.y * 0.35)) * 0.6 + noise(vec2f((world.x - world.z) * 9.0, world.y * 0.8)) * 0.4;
  return clamp(streak * 0.7 + (1.0 - smoothstep(0.0, 0.35, height)) * 0.6, 0.0, 1.0);
}

struct Shaded {
  surface: Surface,
  alpha: f32,
}

fn object_surface(in: ObjectOut, front: bool) -> Shaded {
  let face = select(-1.0, 1.0, front);
  let n = normalize(in.normal) * face;
  let p = in.local;
  let ln = normalize(in.local_normal) * face;
  var s = plain_surface(n);
  var alpha = 1.0;
  s.occlusion = 1.0 - select(in.cover.y, in.cover.x, front);
  let hidden = (in.cover.z * 255.0 - 128.0) / 2000.0;
  let hidden_width = max(fwidth(hidden) * 0.7, 0.0002);
  let concealed = smoothstep(-hidden_width, hidden_width, hidden) * step(0.002, in.cover.z);
  s.local_reflection = step(f32(in.material), 31.0);
  switch (in.material) {
    case 0u: {
      livery(&s, p, ln, in.cover.z > 0.002);
      if (concealed > 0.5) { carbon(&s, p, ln, 0.6); }
    }
    case 1u: {
      carbon(&s, p, ln, 0.75);
      if (concealed > 0.5) { s.albedo = vec3f(0.006); s.coat = 0.0; s.roughness = 0.9; }
    }
    case 2u: {
      let across = abs(in.uv.y - 0.5) * 2.0;
      let spin = object.params.x;
      let wall = smoothstep(0.47, 0.60, across);
      let radius = length(p.yz);
      let angle = in.uv.x;
      s.albedo = mix(vec3f(0.021, 0.020, 0.020), vec3f(0.016), wall);
      let graining = noise(vec2f(angle * 260.0, in.uv.y * 150.0)) * 0.5 + noise(vec2f(angle * 40.0, in.uv.y * 420.0)) * 0.5;
      s.albedo *= mix(mix(0.75, 1.35, graining), 1.0, max(wall, spin));
      s.roughness = mix(0.80, 0.60, wall);
      let pw = max(fwidth(radius), 0.0003);
      let ring = band(radius, 0.297, 0.303, pw) * wall;
      let gaps = mix(step(0.125, abs(fract(angle * 2.0 + 0.25) - 0.5)), 0.75, spin);
      let quarter = fract(angle * 2.0 + 0.25) - 0.5;
      let arc = quarter * sign(p.x) * PI * 0.302;
      let cell = paint_slot(select(11u, 12u, fract(angle + 0.125) > 0.5));
      let text_uv = vec2f(arc / (0.056 * cell.z / cell.w) + 0.5, 0.5 - (radius - 0.300) / 0.056);
      let text = mix(word(text_uv, cell, 0.056, pw), 0.18 * band(radius, 0.284, 0.316, 0.004), spin) * wall;
      let compound = select(select(vec3f(0.72, 0.72, 0.70), vec3f(0.80, 0.52, 0.010), object.params.z < 1.5), vec3f(0.66, 0.018, 0.014), object.params.z < 0.5);
      s.albedo = mix(s.albedo, compound, max(ring * gaps, text) * 0.92);
    }
    case 3u: {
      s.albedo = vec3f(0.028, 0.029, 0.031);
      s.metallic = 0.65;
      s.roughness = 0.34;
      s.coat = 0.25;
    }
    case 20u: {
      s.albedo = vec3f(0.085, 0.087, 0.092);
      s.metallic = 0.75;
      s.roughness = 0.36;
      s.coat = 0.35;
      alpha = 1.0 - step(0.5, object.params.x);
    }
    case 14u: {
      let radius = length(p.yz);
      s.albedo = vec3f(0.024, 0.025, 0.027);
      s.metallic = 0.6;
      s.roughness = 0.5;
      alpha = select(0.0, mix(0.95, 0.5, smoothstep(0.05, 0.20, radius)), object.params.x > 0.5);
    }
    case 15u: {
      let radius = length(p.yz);
      let angle = atan2(p.y, p.z);
      carbon(&s, vec3f(p.x, angle * 0.12, radius), vec3f(1.0, 0.0, 0.0), 0.8);
      let spokes = abs(fract(angle / 6.28318 * 12.0) - 0.5) * 2.0;
      let pw = max(fwidth(radius), 0.0003);
      let blade = band(radius, 0.098, 0.184, pw) * smoothstep(0.72, 0.76 + fwidth(spokes), spokes) * (1.0 - object.params.x);
      s.albedo = mix(s.albedo, vec3f(0.003), blade);
      s.coat *= 1.0 - blade;
      s.albedo = mix(s.albedo, vec3f(0.62), band(radius, 0.190, 0.1935, pw) * 0.8);
    }
    case 16u: { s.albedo = vec3f(0.016, 0.017, 0.019); s.roughness = 0.78; }
    case 18u: {
      let pick = hash21(floor(p.xy * 60.0));
      s.albedo = mix(mix(vec3f(0.5, 0.02, 0.01), vec3f(0.02, 0.25, 0.05), step(0.33, pick)), vec3f(0.6, 0.4, 0.02), step(0.66, pick));
      s.roughness = 0.35;
      s.coat = 0.5;
    }
    case 19u: { s.albedo = vec3f(0.004, 0.005, 0.009); s.roughness = 0.05; s.coat = 1.0; }
    case 4u: {
      let q = p - vec3f(0.0, 0.735, -0.180);
      let pw = max(length(fwidth(q)), 0.0003);
      let base = paint_slot(7u).rgb;
      let second = paint_slot(8u).rgb;
      let third = paint_slot(9u).rgb;
      let fourth = paint_slot(10u).rgb;
      let style = step(0.5, paint_slot(2u).y);
      let sweep = q.z * mix(0.90, 0.60, style) - q.y * mix(0.55, 0.95, style) + abs(q.x) * mix(0.30, 0.65, style);
      var colour = base;
      colour = mix(colour, second, band(sweep, -0.020, 0.045, pw));
      colour = mix(colour, fourth, band(sweep, 0.045, 0.053, pw));
      colour = mix(colour, third, smoothstep(0.075 - pw, 0.075 + pw, sweep));
      colour = mix(colour, second, band(abs(q.x), 0.012, 0.030, pw) * step(0.03, q.y) * style);
      colour = mix(colour, fourth, band(q.y, -0.072, -0.066, pw));
      colour = mix(colour, third, 1.0 - smoothstep(-0.072 - pw, -0.072 + pw, q.y));
      s.albedo = colour;
      s.roughness = 0.4;
      s.coat = 1.0;
      if (concealed > 0.5) {
        s.albedo = mix(vec3f(0.006, 0.006, 0.009), fourth, band(q.y, 0.036, 0.048, pw) * 0.9);
        s.roughness = 0.08;
      }
    }
    case 5u: { s.albedo = vec3f(0.012); s.roughness = 0.82; }
    case 6u: {
      s.albedo = paint_slot(6u).rgb * 0.85;
      let pw = max(fwidth(p.x), 0.0005);
      s.albedo = mix(s.albedo, paint_slot(4u).rgb, band(abs(p.x), 0.235, 0.252, pw));
      s.roughness = 0.88;
    }
    case 7u: { s.albedo = vec3f(0.006, 0.006, 0.009); s.roughness = 0.08; s.coat = 1.0; }
    case 8u: {
      let cell = length(fract(p.xy * 90.0) - 0.5);
      s.albedo = vec3f(0.16, 0.004, 0.004);
      s.roughness = 0.25;
      s.coat = 0.6;
      s.emission = vec3f(26.0, 0.5, 0.22) * object.params.z * (1.0 - smoothstep(0.18, 0.5, cell));
    }
    case 9u: {
      let radius = length(p.yz);
      s.albedo = vec3f(0.035);
      s.roughness = 0.55;
      let heat = object.params.y * band(radius, 0.10, 0.17, 0.02);
      s.emission = vec3f(9.0, 1.55, 0.14) * heat * heat;
    }
    case 10u: { s.albedo = vec3f(0.46, 0.43, 0.40); s.metallic = 1.0; s.roughness = 0.28; }
    case 11u: { s.albedo = vec3f(0.86); s.metallic = 1.0; s.roughness = 0.05; }
    case 12u: {
      s.albedo = paint_slot(4u).rgb;
      if (length(p.yz) < 0.05) { s.albedo = paint_slot(5u).rgb; }
      else if (p.y > 0.9) { s.albedo = select(vec3f(0.012), vec3f(0.62, 0.72, 0.02), paint_slot(2u).y > 0.5); }
      s.roughness = 0.4;
      s.coat = 1.0;
    }
    case 13u: {
      s.albedo = vec3f(0.01);
      s.roughness = 0.2;
      let bar = step(0.78, in.uv.y) * step(in.uv.x, 0.8) * step(0.25, fract(in.uv.x * 16.0));
      let digit = band(in.uv.x, 0.42, 0.58, 0.01) * band(in.uv.y, 0.25, 0.66, 0.01);
      s.emission = vec3f(0.2, 1.4, 0.35) * bar + vec3f(1.2) * digit * 0.8;
    }
    case 32u: {
      let concrete = textureSample(surface_colour, tiled, in.uv * vec2f(0.33, 0.33), 3);
      s.albedo = concrete.rgb * 0.95 * mix(1.0, 0.52, stains(in.world, in.uv.y));
      let slab = 1.0 - smoothstep(0.012, 0.02 + fwidth(in.uv.x), abs(fract(in.uv.x / 4.0) * 4.0 - 2.0));
      s.albedo *= 1.0 - 0.6 * slab;
      s.roughness = 0.86;
    }
    case 33u: {
      let spangle = noise(in.uv * 26.0) * 0.5 + noise(in.uv * 7.0) * 0.5;
      s.albedo = vec3f(0.42, 0.43, 0.435) * mix(0.72, 1.05, spangle) * mix(1.0, 0.62, stains(in.world, in.uv.y));
      s.metallic = 0.85;
      s.roughness = mix(0.42, 0.62, spangle);
      let bolt = length(vec2f(fract(in.uv.x / 2.0) * 2.0 - 1.0, fract(in.uv.y / 0.36) * 0.36 - 0.18));
      s.albedo *= mix(0.45, 1.0, smoothstep(0.012, 0.02, bolt));
    }
    case 34u: { s.albedo = vec3f(0.34, 0.35, 0.36); s.metallic = 0.8; s.roughness = 0.5; }
    case 35u: {
      let q = in.uv * mat2x2f(0.7071, 0.7071, -0.7071, 0.7071) / 0.055;
      let g = abs(fract(q) - 0.5);
      let w = max(fwidth(q.x), fwidth(q.y));
      let wire = 1.0 - smoothstep(0.036, 0.036 + w, min(0.5 - g.x, 0.5 - g.y));
      alpha = mix(wire, 0.05, smoothstep(0.12, 0.42, w));
      s.albedo = vec3f(0.30, 0.31, 0.32);
      s.metallic = 0.6;
      s.roughness = 0.55;
    }
    case 36u: {
      let kind = floor(in.uv.y);
      let palette = board_palette(kind);
      let uv = vec2f(in.uv.x, 1.0 - fract(in.uv.y));
      let text = decal(uv, row_cell(kind, 0.0, 2048.0));
      s.albedo = mix(palette[0], palette[1], text) * mix(1.0, 0.72, stains(in.world, fract(in.uv.y)) * 0.6);
      s.roughness = 0.42;
    }
    case 37u: {
      let seam = min(abs(fract(in.uv.x / 1.2) * 1.2 - 0.6), abs(fract(in.uv.y / 2.4) * 2.4 - 1.2));
      s.albedo = vec3f(0.56, 0.575, 0.59) * mix(1.0, 0.80, stains(in.world, 1.0) * 0.7);
      s.albedo *= mix(0.55, 1.0, smoothstep(0.006, 0.012 + fwidth(in.uv.x), seam));
      s.roughness = 0.38;
    }
    case 38u: {
      s.albedo = vec3f(0.02, 0.028, 0.032);
      s.roughness = 0.04;
      s.coat = 1.0;
      alpha = 0.62;
    }
    case 39u: {
      let row = floor(in.world.y * 0.6);
      s.albedo = mix(vec3f(0.018, 0.050, 0.19), vec3f(0.55, 0.045, 0.02), step(0.72, hash21(vec2f(floor((in.world.x + in.world.z) * 0.09), row))));
      s.roughness = 0.45;
    }
    case 40u: {
      let kind = floor(in.uv.x * 0.5);
      let tone = fract(in.uv.x);
      let depth = in.uv.y;
      let shirt = shirt_colour(fract(tone * 7.31 + depth * 3.17), depth);
      let skin = mix(vec3f(0.36, 0.21, 0.145), vec3f(0.10, 0.052, 0.032), depth * depth);
      let hair = mix(vec3f(0.012, 0.009, 0.007), vec3f(0.10, 0.060, 0.030), step(0.75, depth));
      let cap = mix(hair, shirt_colour(tone, 1.0 - depth), step(0.52, tone));
      let trousers = mix(vec3f(0.020, 0.030, 0.055), vec3f(0.13, 0.115, 0.09), step(0.66, tone));
      if (kind < 0.5) { s.albedo = shirt; }
      else if (kind < 1.5) { s.albedo = mix(skin, cap, smoothstep(0.10, 0.22, ln.y)); }
      else { s.albedo = trousers; }
      s.roughness = 0.88;
      s.occlusion = 0.7;
    }
    case 41u: {
      s.albedo = vec3f(0.024) * mix(0.8, 1.6, noise(in.uv * vec2f(1.2, 6.0)));
      s.albedo = mix(s.albedo, vec3f(0.58, 0.58, 0.56), band(in.uv.y, 0.78, 0.98, 0.01));
      s.roughness = 0.66;
    }
    case 42u: {
      let rib = fract(in.uv.x * 3.2);
      s.albedo = vec3f(0.50, 0.52, 0.54);
      s.metallic = 0.35;
      s.roughness = 0.42;
      s.albedo *= mix(0.72, 1.0, smoothstep(0.0, 0.16, abs(rib - 0.5) * 2.0));
    }
    case 43u: { s.albedo = vec3f(0.06, 0.004, 0.004); s.roughness = 0.2; s.coat = 0.8; s.emission = vec3f(24.0, 0.7, 0.3) * frame.options.w; }
    case 44u: { s.albedo = vec3f(0.24, 0.25, 0.27); s.roughness = 0.7; s.emission = vec3f(0.18, 0.19, 0.21) * mix(0.5, 1.0, noise(in.uv * 1.3)); }
    case 45u: {
      let cell = floor(in.uv * vec2f(2.2, 5.0));
      s.albedo = vec3f(0.01);
      s.roughness = 0.2;
      s.emission = mix(vec3f(0.05, 0.4, 1.1), vec3f(0.9, 0.8, 0.5), hash21(cell)) * step(0.3, hash21(cell + 9.0)) * 0.9;
    }
    case 46u: { s.albedo = vec3f(0.66, 0.67, 0.68) * mix(1.0, 0.86, noise(in.uv * 2.0)); s.roughness = 0.42; }
    case 47u: { s.albedo = vec3f(0.55, 0.028, 0.014); s.roughness = 0.40; }
    case 48u: { s.albedo = vec3f(0.022, 0.023, 0.025); s.roughness = 0.55; }
    case 49u: {
      let row = 10.0 + floor(in.uv.y);
      let uv = vec2f(in.uv.x, 1.0 - fract(in.uv.y));
      let small = step(1.0, in.uv.y);
      let text = decal(uv, row_cell(row, 0.0, 2048.0));
      s.albedo = mix(mix(vec3f(0.008, 0.016, 0.055), vec3f(0.72), small), mix(vec3f(0.78), vec3f(0.012), small), text);
      s.roughness = 0.4;
    }
    case 50u: { s.albedo = vec3f(0.5); s.emission = vec3f(3.2, 3.25, 3.3) * step(0.72, fract(in.uv.x * 0.7)) * step(0.3, fract(in.uv.y * 0.45)); }
    default: { s.albedo = vec3f(1.0, 0.0, 1.0); }
  }
  s.coat_normal = n;
  return Shaded(s, alpha);
}

struct Covered {
  @location(0) colour: vec4f,
  @builtin(sample_mask) mask: u32,
}

@fragment fn object_fragment(in: ObjectOut, @builtin(front_facing) front: bool) -> Covered {
  let shaded = object_surface(in, front);
  if (shaded.alpha <= 0.0) { discard; }
  let colour = haze(shade(shaded.surface, in.world, in.clip.xy), in.world);
  var mask = 15u;
  if (shaded.alpha < 0.95) {
    let checker = (u32(in.clip.x) + u32(in.clip.y)) % 2u;
    mask = select(9u, 6u, checker == 0u);
  }
  return Covered(vec4f(colour, 1.0), mask);
}

@fragment fn object_blended(in: ObjectOut, @builtin(front_facing) front: bool) -> @location(0) vec4f {
  let shaded = object_surface(in, front);
  let v = normalize(frame.eye.xyz - in.world);
  let edge = pow(1.0 - abs(dot(v, normalize(in.normal))), 5.0);
  let alpha = select(shaded.alpha, clamp(shaded.alpha + edge, 0.0, 1.0), in.material == 38u);
  if (alpha < 0.004) { discard; }
  let colour = haze(shade(shaded.surface, in.world, in.clip.xy), in.world);
  return vec4f(colour * alpha, alpha);
}
