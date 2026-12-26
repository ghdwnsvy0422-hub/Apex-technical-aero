struct Object {
  model: mat4x4f,
  previous: mat4x4f,
  params: vec4f,
  soil: vec4f,
  pose: vec4f,
  flex: vec4f,
}

@group(1) @binding(0) var<uniform> object: Object;

struct ObjectIn {
  @location(0) pos: vec3f,
  @location(1) folded: vec2f,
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

struct Posed {
  pos: vec3f,
  normal: vec3f,
}

fn unfolded(flat_normal: vec2f) -> vec3f {
  let depth = 1.0 - abs(flat_normal.x) - abs(flat_normal.y);
  let under = max(-depth, 0.0);
  return normalize(vec3f(flat_normal - select(vec2f(-under), vec2f(under), flat_normal >= vec2f(0.0)), depth));
}

fn hinged(part: Posed, pivot: vec2f, angle: f32) -> Posed {
  let s = sin(angle);
  let c = cos(angle);
  let arm = part.pos.yz - pivot;
  return Posed(vec3f(part.pos.x, pivot + vec2f(arm.x * c - arm.y * s, arm.x * s + arm.y * c)),
    vec3f(part.normal.x, part.normal.y * c - part.normal.z * s, part.normal.y * s + part.normal.z * c));
}

fn posed(in: ObjectIn) -> Posed {
  var part = Posed(in.pos, unfolded(in.folded));
  if (object.flex.z < 0.5 || object.flex.z > 1.5) { return part; }
  let kind = in.material & 255u;
  let side = abs(in.pos.x);
  if (in.uv.x > 9.5 && in.uv.x < 10.5) { part = hinged(part, vec2f(0.962, 2.312), 0.42 * object.pose.x); }
  if (in.uv.x > 10.5 && in.uv.x < 11.5) {
    let out_there = side / 0.625;
    part = hinged(part, vec2f(0.140, -2.815 + 0.112 * out_there * out_there), 0.19 * object.pose.x);
  }
  if (object.params.y > 0.5 && (kind == 4u || kind == 6u || kind == 7u)) { return Posed(vec3f(0.0, 0.32, -0.40), vec3f(0.0, 1.0, 0.0)); }
  if (kind == 4u || kind == 7u) {
    part.pos += clamp(vec3f(object.pose.z * 0.00085, object.flex.y * 0.0003, object.pose.w * 0.0007), vec3f(-0.035), vec3f(0.035)) * smoothstep(0.58, 0.70, in.pos.y);
  }
  let hum = sin(frame.options.z * 61.0 + object.soil.z) * object.flex.x;
  if (in.pos.z > 1.6) {
    let give = smoothstep(0.45, 0.85, in.pos.y) * smoothstep(1.62, 1.78, in.pos.z);
    part.pos += vec3f(hum * 0.0012, -0.007 * object.flex.x + hum * 0.0008, 0.012 * object.flex.x) * give;
  }
  if (in.pos.z < -2.19) {
    let far = smoothstep(0.15, 0.90, side);
    part.pos.y -= (0.012 * object.flex.x + hum * 0.0012) * far;
    let hurt = abs(object.pose.y);
    if (hurt > 0.5) {
      let bent = clamp((in.pos.x * sign(object.pose.y) - 0.14) / 0.55, 0.0, 1.0);
      part.pos += vec3f(0.0, -0.030, 0.045) * hurt * bent * bent * vec3f(1.0, mix(0.6, 1.4, noise(vec2f(in.pos.x * 9.0, in.pos.z * 7.0))), 1.0);
      part.pos.y = max(part.pos.y, 0.012);
    }
  }
  return part;
}

@vertex fn object_shadow_vertex(in: ObjectIn) -> @builtin(position) vec4f {
  var part = posed(in);
  if (torn_off(in.pos)) { part.pos.x = 0.455 * sign(object.pose.y); }
  return frame.view_proj * pressed((object.model * vec4f(part.pos, 1.0)).xyz, object.model, in.material & 255u);
}

fn is_pillar(p: vec3f) -> bool {
  let from_top = (p.z + 0.925) / -0.240;
  return object.flex.w > 0.01 && object.flex.w < 1.01 && object.flex.z > 0.5 && object.flex.z < 1.5 && abs(p.x) < 0.060 && from_top > -0.02 && p.z > -1.25 && p.y > mix(0.878, 0.652, clamp(from_top, 0.0, 1.0)) - 0.090 && p.y > 0.655 && p.y < 0.868;
}

fn torn_off(p: vec3f) -> bool {
  if (object.flex.z < 0.5 || object.flex.z > 1.5 || abs(object.pose.y) < 1.5 || p.z > -2.19) { return false; }
  let edge = 0.455 + 0.085 * (noise(vec2f(p.z * 21.0, 3.0)) - 0.5) + 0.05 * (noise(vec2f(p.z * 74.0, p.y * 30.0)) - 0.5) + 0.12 * (p.z + 2.6);
  return p.x * sign(object.pose.y) > edge;
}

const TYRE_RADIUS: f32 = 0.355;

fn pressed(at: vec3f, model: mat4x4f, kind: u32) -> vec4f {
  if (object.flex.z < 1.5) { return vec4f(at, 1.0); }
  let up = object.pose.xyz;
  let squash = object.pose.w;
  var place = at - up * squash;
  if (kind == 2u) {
    let arm = at - model[3].xyz;
    let axle = model[0].xyz;
    let aside = dot(arm, axle);
    let height = dot(arm, up);
    let soft = smoothstep(0.245, 0.335, length(arm - axle * aside));
    let near = pow(clamp(-height / TYRE_RADIUS, 0.0, 1.0), 7.0);
    let belly = smoothstep(0.240, 0.285, length(arm - axle * aside)) * smoothstep(0.06, 0.12, abs(aside));
    place += up * max(squash - TYRE_RADIUS - height, 0.0);
    place += axle * (sign(aside) * belly * squash * 0.85 + soft * object.flex.x) * near;
  }
  return vec4f(place, 1.0);
}

@vertex fn object_vertex(in: ObjectIn) -> ObjectOut {
  var out: ObjectOut;
  let part = posed(in);
  let kind = in.material & 255u;
  let world = pressed((object.model * vec4f(part.pos, 1.0)).xyz, object.model, kind);
  out.world = world.xyz;
  out.normal = (object.model * vec4f(part.normal, 0.0)).xyz;
  out.local = in.pos;
  out.local_normal = unfolded(in.folded);
  out.uv = in.uv;
  out.material = in.material & 255u;
  out.cover = vec3f(f32((in.material >> 8u) & 255u), f32((in.material >> 16u) & 255u), f32(in.material >> 24u)) / 255.0;
  out.clip = frame.view_proj * world;
  out.now = out.clip;
  out.before = frame.previous_view_proj * pressed((object.previous * vec4f(part.pos, 1.0)).xyz, object.previous, kind);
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
  let uv = planar(local, normal) * 620.0;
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

fn bump(n: vec3f, world: vec3f, height: f32) -> vec3f {
  let dx = dpdx(world);
  let dy = dpdy(world);
  let a = cross(dy, n);
  let b = cross(n, dx);
  let area = dot(dx, a);
  let slope = (a * dpdx(height) + b * dpdy(height)) * sign(area);
  return normalize(abs(area) * n - slope);
}

fn unpack_colour(packed: f32) -> vec3f {
  let whole = u32(max(packed, 0.0) + 0.5);
  let c = vec3f(f32((whole >> 16u) & 255u), f32((whole >> 8u) & 255u), f32(whole & 255u)) / 255.0;
  return pow(c, vec3f(2.2));
}

fn legend_at(p: vec3f, dx: vec3f, dy: vec3f) -> vec4f {
  let scale = vec2f(1.0 / 0.300, -1.0 / 0.160);
  let ink = textureSampleGrad(legend, clamped, p.xy * scale + 0.5, dx.xy * scale * 0.6, dy.xy * scale * 0.6);
  return vec4f(ink.rgb, ink.a);
}

fn creases(p: vec3f) -> f32 {
  let bent = noise(p.xz * 9.0 + p.y * 5.0);
  let across = noise(vec2f(p.z * 24.0 + p.x * 17.0 * sign(p.x) + bent * 2.2, p.x * 7.0 + p.y * 9.0));
  let fine = noise(vec2f(p.z * 47.0 - p.y * 31.0 + bent * 3.0, p.x * 23.0 + 8.0));
  let ridge = 1.0 - abs(across * 2.0 - 1.0);
  let hair = 1.0 - abs(fine * 2.0 - 1.0);
  return clamp(1.0 - ridge * ridge * ridge * 0.85 - hair * hair * hair * hair * 0.30, 0.0, 1.0);
}

fn stitches(edge: f32, along: f32, pw: f32) -> f32 {
  let thread = band(abs(edge), 0.0, 0.00045, max(pw * 0.6, 0.0001));
  let gap = smoothstep(0.18, 0.30, abs(fract(along / 0.0030) - 0.5) * 2.0);
  return thread * mix(1.0, gap, 1.0 - smoothstep(0.0004, 0.0012, pw));
}

fn woven(p: vec3f, ln: vec3f, pitch: f32) -> f32 {
  let q = planar(p, ln) / pitch * 6.2831853;
  return sin(q.x) * sin(q.y);
}

const HEADER: u32 = 17u;
const OWN: u32 = 22u;
const COAT_SIZE: vec2f = vec2f(3392.0, 1008.0);

var<private> lacquer: vec3f;
var<private> sticker: f32;

fn wobble(p: vec3f, size: f32) -> vec3f {
  let q = p / size;
  return vec3f(noise(q.yz + q.x * vec2f(0.61, -0.43)), noise(q.zx + q.y * vec2f(-0.57, 0.38) + 17.0), noise(q.xy + q.z * vec2f(0.47, 0.66) + 41.0)) - 0.5;
}

fn lacquered(s: ptr<function, Surface>, p: vec3f, n: vec3f, world: vec3f, pw: f32) {
  if ((*s).coat <= 0.01) { return; }
  let peel = 1.0 - smoothstep(0.0010, 0.0032, pw);
  let slow = 1.0 - smoothstep(0.02, 0.06, pw);
  var bend = wobble(p, 0.150) * 0.015 * slow;
  if (peel > 0.0) { bend += (wobble(p, 0.0085) * 0.0065 + wobble(p, 0.0034) * 0.0040) * peel; }
  lacquer = normalize(lacquer + (object.model * vec4f(bend, 0.0)).xyz);
  let near = 1.0 - smoothstep(0.0006, 0.0022, pw);
  if (near > 0.0) { lacquer = bump(lacquer, world, sticker * 0.00007 * near); }
  let touched = smoothstep(-1.05, -0.65, p.z) * (1.0 - smoothstep(0.75, 1.35, p.z)) * smoothstep(0.42, 0.58, p.y);
  let wiped = smoothstep(0.50, 0.78, noise(vec2f(p.z * 9.0 + p.y * 5.0, p.y * 13.0 - p.z * 4.0))) * (0.55 + 0.45 * noise(vec2f(p.z * 190.0, p.y * 60.0 + p.x * 40.0)));
  (*s).coat *= 1.0 - 0.38 * touched * wiped;
  let hair = 1.0 - smoothstep(0.0005, 0.0018, pw);
  if (hair <= 0.0) { return; }
  for (var k = 0; k < 2; k++) {
    let turn = select(vec2f(0.985, 0.174), vec2f(0.905, -0.425), k == 1);
    let flat_place = vec2f(p.z, p.y + p.x * 0.7);
    let q = vec2f(dot(flat_place, turn), dot(flat_place, vec2f(-turn.y, turn.x))) / vec2f(0.21, 0.026) + f32(k) * 13.7 + object.soil.z;
    let cell = floor(q);
    let f = fract(q);
    let line = abs(f.y - mix(0.3, 0.7, hash21(cell + 3.1)) - (noise(vec2f(q.x * 3.0, cell.y)) - 0.5) * 0.25) * 0.026;
    let reach = smoothstep(0.05, 0.2, f.x) * (1.0 - smoothstep(0.35, 0.95, f.x + hash21(cell + 8.8) * 0.4));
    let nick = (1.0 - smoothstep(0.0, max(0.00035, pw * 0.8), line)) * reach * step(hash21(cell), 0.10 + object.soil.x * 0.35) * hair;
    (*s).albedo = mix((*s).albedo, (*s).albedo * 0.5 + vec3f(0.10), nick * 0.45);
    (*s).coat *= 1.0 - nick * 0.7;
  }
}

fn coat_at(p: vec3f) -> vec2f {
  let scale = 4268.0 / (7.3 - abs(p.x));
  return vec2f(1467.0 - (p.z - 0.067) * scale, clamp(371.0 - (p.y - 0.543) * scale, 1.0, 743.0));
}

fn coat_layer(side: f32) -> i32 {
  return i32((object.params.w % 100.0) * 0.5 + 0.01) * 2 + select(1, 0, side > 0.0);
}

fn deepened(colour: vec3f) -> vec3f {
  let blue = smoothstep(0.25, 0.70, 1.0 - max(colour.r, colour.g) / max(colour.b, 0.001));
  return colour * (1.0 - paint_slot(3u).w * blue);
}

fn coat_sample(px: vec2f, side: f32, inked: f32, lying: f32, dx: vec2f, dy: vec2f, limit: f32) -> vec4f {
  let shrink = min(1.0, limit / max(max(length(dx), length(dy)), 0.001));
  let layer = coat_layer(side);
  let full = textureSampleGrad(coats, clamped, px / COAT_SIZE, layer, dx * shrink / COAT_SIZE, dy * shrink / COAT_SIZE);
  var plain = textureSampleGrad(grounds, clamped, px / COAT_SIZE, layer, dx * shrink / COAT_SIZE, dy * shrink / COAT_SIZE);
  if (lying > 0.01) {
    var spread = vec4f(0.0);
    for (var k = -4; k <= 4; k++) {
      spread += textureSampleLevel(grounds, clamped, (px + vec2f(f32(k) * 2.0 * lying, 0.0)) / COAT_SIZE, layer, 1.0 * lying);
    }
    plain = spread / 9.0;
  }
  sticker = smoothstep(0.02, 0.16, distance(full.rgb, plain.rgb)) * inked;
  let finish = paint_slot(12u);
  if (finish.w <= 0.0) {
    let flat_colour = mix(plain, full, inked);
    return vec4f(deepened(flat_colour.rgb), flat_colour.a);
  }
  let light = dot(plain.rgb, vec3f(0.3, 0.6, 0.1));
  let ground = mix(plain.rgb, finish.rgb * (0.86 + 0.28 * smoothstep(0.02, 0.45, light)), finish.w);
  var most = 0.10;
  var inks: array<vec3f, 8>;
  var low = plain.rgb;
  var high = plain.rgb;
  for (var k = 0; k < 8; k++) {
    let at = (px + vec2f(cos(f32(k) * 0.7854), sin(f32(k) * 0.7854)) * max(5.0, max(length(dx), length(dy)) * shrink * 1.5)) / COAT_SIZE;
    let ink = textureSampleGrad(coats, clamped, at, layer, dx * shrink / COAT_SIZE, dy * shrink / COAT_SIZE).rgb;
    let under = textureSampleGrad(grounds, clamped, at, layer, dx * shrink / COAT_SIZE, dy * shrink / COAT_SIZE).rgb;
    inks[k] = ink;
    low = min(low, under);
    high = max(high, under);
  }
  for (var k = 0; k < 8; k++) { most = max(most, distance(inks[k], clamp(inks[k], low, high))); }
  let nearest = clamp(full.rgb, low, high);
  let mark = clamp(distance(full.rgb, nearest) / most * 1.08, 0.0, 1.0);
  let painted = max(full.rgb + (ground - nearest) * (1.0 - mark), vec3f(0.0));
  return vec4f(mix(ground, painted, inked), mix(plain.a, full.a, inked));
}

fn coat_strip(p: vec3f, box: vec4f, inner: f32, outer: f32, spin: f32, pw: f32) -> vec4f {
  let side = sign(p.x);
  let turn = atan2(p.y, -p.z * side) / 6.2831853;
  let row = box.y + clamp((outer - length(p.yz)) / (outer - inner), 0.01, 0.99) * box.w;
  let layer = coat_layer(side);
  let level = clamp(log2(max(pw * box.z / 1.6, 1.0)), 0.0, 3.0);
  if (spin < 0.5) {
    return textureSampleLevel(coats, clamped, vec2f(box.x + fract(turn) * box.z, row) / COAT_SIZE, layer, level);
  }
  var total = vec4f(0.0);
  for (var i = 0; i < 12; i++) {
    total += textureSampleLevel(coats, clamped, vec2f(box.x + fract(turn + f32(i) / 12.0) * box.z, row) / COAT_SIZE, layer, 3.0);
  }
  return total / 12.0;
}

fn paint_slot(slot: u32) -> vec4f {
  return paint[select(u32(object.params.w + 0.5), OWN, object.params.w > 99.0) * HEADER + slot];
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
  return total;
}

fn soiled(s: ptr<function, Surface>, p: vec3f, n: vec3f, hold: f32) {
  let dust = object.soil.x * hold;
  let mud = object.soil.y * hold;
  if (dust + mud <= 0.001) { return; }
  let shift = object.soil.z * 3.7;
  let pw = max(length(fwidth(p)), 0.0001);
  let front = smoothstep(-0.1, 0.8, -n.z);
  let side = abs(p.x);
  let low = 1.0 - smoothstep(0.06, 0.60, p.y);
  let ahead = smoothstep(-1.50, -1.05, p.z) * (1.0 - smoothstep(-0.9, 1.5, p.z)) * smoothstep(0.25, 0.60, side) * low;
  let behind = smoothstep(1.65, 2.0, p.z) * (1.0 - smoothstep(0.35, 0.95, p.y));
  let wake = clamp(ahead + behind, 0.0, 1.0);
  let across = p.y + p.x * 0.62;
  let fine = 1.0 - smoothstep(0.002, 0.010, pw);
  let streak = noise(vec2f(p.z * 1.3 + shift, across * 34.0)) * 0.6 + mix(0.5, noise(vec2f(p.z * 4.0 - shift, across * 120.0)), fine) * 0.4;
  let cloud = layered_noise(vec2f(p.z * 2.6 + p.y * 2.0 + shift, p.x * 3.4 + p.y * 3.0));
  let film = clamp(dust * (0.26 + 0.62 * front + 0.45 * low + 0.75 * wake) * mix(0.30, 1.45, cloud) * mix(0.25, 1.65, streak), 0.0, 0.9);
  let film_tone = mix(vec3f(0.120, 0.108, 0.090), vec3f(0.034, 0.032, 0.030), clamp(wake * 0.6 + streak * 0.35, 0.0, 1.0));
  (*s).albedo = mix((*s).albedo, film_tone, film * 0.72);
  (*s).roughness = mix((*s).roughness, 0.86, film);
  (*s).coat *= 1.0 - film * 0.8;
  (*s).metallic *= 1.0 - film * 0.7;

  let haze = clamp(mud * (low * 0.55 + wake * 0.45) * mix(0.35, 1.3, cloud) * mix(0.5, 1.3, streak), 0.0, 0.8);
  let earth = mix(vec3f(0.155, 0.112, 0.066), vec3f(0.085, 0.062, 0.038), noise(vec2f(p.z * 19.0, across * 23.0)));
  (*s).albedo = mix((*s).albedo, earth, haze);
  (*s).roughness = mix((*s).roughness, 0.93, haze);
  (*s).coat *= 1.0 - haze;

  let lane = across / 0.0055;
  let run = p.z / mix(0.10, 0.32, hash21(vec2f(floor(lane), 4.0))) + hash21(vec2f(floor(lane), 9.0)) * 7.0 + shift;
  let mark = vec2f(floor(run), floor(lane));
  let taper = smoothstep(0.0, 0.10, fract(run)) * (1.0 - smoothstep(0.15, 1.0, fract(run)));
  let smear = taper * (1.0 - smoothstep(0.12, 0.42, abs(fract(lane) - 0.5))) * step(hash21(mark), dust * (0.06 + 0.10 * front + 0.22 * wake + 0.10 * low)) * fine * (1.0 - smoothstep(0.35, 0.8, -n.z));
  (*s).albedo = mix((*s).albedo, vec3f(0.022, 0.021, 0.020), smear * 0.75);
  (*s).roughness = mix((*s).roughness, 0.8, smear);

  let ahead_facing = abs(n.z) > 0.6;
  let flat_place = select(vec2f(p.z * 0.42, across), p.xy, ahead_facing);
  for (var k = 0; k < 3; k++) {
    let size = select(select(0.034, 0.0145, k == 1), 0.0062, k == 2);
    let shown = 1.0 - smoothstep(size * 0.12, size * 0.45, pw);
    if (shown <= 0.0) { continue; }
    let q = flat_place / size + f32(k) * 19.3 + shift;
    let cell = floor(q);
    let chance = hash21(cell);
    let centre = vec2f(hash21(cell + 7.1), hash21(cell + 3.9)) * 0.44 + 0.28;
    let radius = mix(0.05, 0.27, hash21(cell + 11.7) * hash21(cell + 2.3));
    let offset = fract(q) - centre;
    let ragged = (noise(q * 7.0) - 0.5) * 0.9 + (noise(q * 17.0) - 0.5) * 0.6;
    let away = length(offset * vec2f(1.0, mix(0.6, 1.5, hash21(cell + 5.5)))) - radius * ragged;
    let blot = (1.0 - smoothstep(radius * 0.55, radius * 0.95, away)) * shown * mix(0.45, 1.0, hash21(cell + 13.0));
    let grit = blot * step(chance, dust * (0.10 + 0.50 * front + 0.40 * wake) * mix(0.6, 1.5, f32(k) * 0.5));
    let bug = step(0.72, hash21(cell + 23.0)) * front;
    let chip = step(hash21(cell + 31.0), 0.35) * front * step(1.5, f32(k));
    (*s).albedo = mix((*s).albedo, mix(mix(vec3f(0.014), vec3f(0.12, 0.10, 0.045), bug), vec3f(0.20, 0.20, 0.21), chip), grit * 0.88);
    let drop = blot * step(1.0 - mud * clamp(low * 0.65 + wake * 0.55 + 0.10 * front, 0.0, 0.9), chance);
    (*s).albedo = mix((*s).albedo, earth * mix(0.7, 1.1, hash21(cell + 41.0)), drop);
    let stuck = max(grit, drop);
    (*s).roughness = mix((*s).roughness, 0.88, stuck);
    (*s).coat *= 1.0 - stuck * 0.9;
    (*s).metallic *= 1.0 - stuck;
  }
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
  var bare = 0.0;
  let px = coat_at(p);
  let dx = dpdx(px);
  let dy = dpdy(px);
  if (part < 0.5) {
    let side = select(sign(n.x), sign(p.x), abs(p.x) > 0.03);
    let coat = coat_sample(px, side, smoothstep(0.05, 0.15, n.x * side), 1.0 - smoothstep(0.12, 0.40, n.x * side), dx, dy, 64.0);
    colour = coat.rgb;
    metal *= 1.0 - smoothstep(0.02, select(0.09, 0.30, paint_slot(13u).w > 0.5), distance(colour, head.rgb));
    bare = 1.0 - smoothstep(0.35, 0.65, coat.a);
  }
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
    var ink = paint[at];
    let own = paint_slot(12u);
    if (own.w > 0.0) {
      let light = dot(ink.rgb, vec3f(0.3, 0.6, 0.1));
      ink = vec4f(mix(ink.rgb, own.rgb * (0.72 + 0.42 * smoothstep(0.02, 0.45, light)), own.w), mix(ink.w, paint_slot(13u).x, own.w));
    }
    colour = mix(colour, ink.rgb, cover);
    metal = mix(metal, ink.w, cover);
    bare *= 1.0 - cover;
  }
  let stamps = u32(info.w);
  let step_x = dpdx(p);
  let step_y = dpdy(p);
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
      let slope = turn.y * sign(place.x);
      q = vec2f(q.x * turn.x + q.y * slope, q.y * turn.x - q.x * slope);
    } else {
      q = vec2f((place.x - p.x) * -sign(n.z), p.y - place.y);
      facing = step(0.15, select(abs(n.z), n.z, ink.w > 2.5));
    }
    if (facing < 0.5 || abs(q.x) > place.z || abs(q.y) > place.w) { continue; }
    let x = abs(p.x);
    if (x < turn.z || x > turn.w || p.z < depth.x || p.z > depth.y) { continue; }
    let uv = vec2f(q.x / place.z, -q.y / place.w) * 0.5 + 0.5;
    let plane = select(select(vec2u(0u, 1u), vec2u(0u, 2u), ink.w < 1.5), vec2u(2u, 1u), ink.w < 0.5);
    let grain = max(length(vec2f(step_x[plane.x], step_x[plane.y])), length(vec2f(step_y[plane.x], step_y[plane.y])));
    let cover = word(uv, paint[at + 4u], place.w * 2.0, max(grain, 0.0002));
    let clear = select(ink.rgb, vec3f(0.012), ink.w > 3.5 && dot(colour, vec3f(0.33)) > 0.22);
    colour = mix(colour, clear, cover);
    metal *= 1.0 - cover;
    bare *= 1.0 - cover;
    sticker = max(sticker, cover);
  }
  let flake = hash21(floor(planar(p, n) * 1700.0));
  let flake_near = 1.0 - smoothstep(0.0004, 0.0016, pw);
  colour *= 1.0 + min(metal * 1.4, 1.0) * flake_near * (flake * flake * 1.1 - 0.35);
  (*s).albedo = colour;
  (*s).metallic = metal;
  (*s).roughness = mix(0.52, 0.36, info.x);
  let finish = paint_slot(13u);
  if (finish.w > 0.5) { (*s).roughness = mix(0.45, finish.y, clamp(metal * 2.0 + 1.0 - finish.x, 0.0, 1.0)); }
  (*s).coat = info.x;
  if (part > 0.5) {
    (*s).roughness = max((*s).roughness, 0.52);
    (*s).coat *= 0.45;
  }
  if (bare > 0.01) {
    var weave = *s;
    carbon(&weave, p, n, 0.7);
    (*s).albedo = mix(colour, weave.albedo, bare);
    (*s).roughness = mix((*s).roughness, weave.roughness, bare);
    (*s).coat = mix((*s).coat, weave.coat, bare);
  }
  if (sculpted) {
    let joints = seams(p, pw);
    (*s).albedo = mix((*s).albedo, vec3f(0.006), joints.x);
    (*s).albedo = mix((*s).albedo, vec3f(0.10), joints.y);
    (*s).metallic = mix((*s).metallic, 1.0, joints.y);
    (*s).coat *= 1.0 - max(joints.x, joints.y);
  }
}

fn star(q: vec2f, r: f32) -> f32 {
  let turn = atan2(q.x, q.y);
  let slice = 2.0 * PI / 5.0;
  let a = abs(turn - slice * round(turn / slice));
  let at = length(q) * vec2f(cos(a), sin(a));
  let tip = vec2f(r, 0.0);
  let notch = r * 0.40 * vec2f(cos(slice * 0.5), sin(slice * 0.5));
  let edge = notch - tip;
  return dot(at - tip, normalize(vec2f(-edge.y, edge.x))) * -1.0;
}

fn lid_mark(kind: u32, uv: vec2f, soft: f32) -> f32 {
  let u = abs(uv.x);
  let v = uv.y;
  if (kind == 5u) { return 1.0 - smoothstep(1.0 - soft, 1.0 + soft, length(uv)); }
  if (kind == 6u) {
    var ink = 0.0;
    for (var i = 0; i < 4; i++) {
      let k = f32(i);
      let reach = 1.0 - k * 0.17;
      let middle = 0.75 - k * 0.44 - 0.35 * u * u + 0.10 * k * u;
      let wide = 0.17 * sqrt(max(1.0 - u / reach, 0.0));
      ink = max(ink, (1.0 - smoothstep(wide - soft, wide + soft, abs(v - middle))) * smoothstep(0.08 - soft, 0.08 + soft, u) * step(u, reach));
    }
    return ink;
  }
  if (kind == 7u) {
    let along = uv.x;
    let bend = 0.25 * along * along - 0.12;
    let away = abs(v - bend);
    let grown = (1.0 - along * 0.9) * 0.42 * smoothstep(-1.0, -0.72, along);
    let leaf = smoothstep(0.20 - soft, 0.20 + soft, abs(fract(along * 5.5 - away * 1.6) - 0.5));
    let stem = 1.0 - smoothstep(0.035 - soft, 0.035 + soft, away);
    return max(stem * step(abs(along), 1.0), leaf * (1.0 - smoothstep(grown - soft, grown + soft, away)) * step(abs(along), 1.0));
  }
  if (kind == 8u) {
    let down = clamp(0.5 - v * 0.5, 0.0, 1.0);
    let wide = 0.035 + 0.92 * pow(down, 2.4);
    var ink = 1.0 - smoothstep(wide - soft, wide + soft, u);
    let arch = 0.50 * sqrt(clamp((down - 0.76) / 0.24, 0.0, 1.0));
    ink *= smoothstep(arch - soft, arch + soft, u + step(down, 0.76));
    let gap = band(down, 0.52, 0.66, soft) * (1.0 - smoothstep(wide * 0.45 - soft, wide * 0.45 + soft, u));
    return ink * (1.0 - gap) * step(abs(v), 1.0);
  }
  if (kind == 9u) {
    let x = uv.x;
    let body = 0.36 * sqrt(clamp((x + 0.78) / 0.35, 0.0, 1.0)) * pow(clamp((1.0 - x) / 1.4, 0.0, 1.0), 0.8);
    let away = abs(v - 0.40 * x * x + 0.15);
    let stem = band(x, -1.0, -0.70, soft) * (1.0 - smoothstep(0.08 - soft, 0.08 + soft, abs(v - 0.10 + (x + 0.7) * 0.8)));
    return max((1.0 - smoothstep(body - soft, body + soft, away)) * step(0.001, body), stem);
  }
  return max(1.0 - smoothstep(0.26 - soft, 0.26 + soft, u), 1.0 - smoothstep(0.20 - soft, 0.20 + soft, abs(v - 0.25))) * step(u, 1.0) * step(abs(v), 1.0);
}

fn lid_flow(q: vec3f, shift: f32, count: f32, strength: f32) -> f32 {
  let flow = q / 0.125;
  let twist = noise(vec2f(flow.y * 1.1 + shift, flow.z * 1.2 + abs(flow.x) * 0.6)) * strength;
  return sin((flow.y * 0.6 + flow.z * 0.35) * count * 0.16 + twist * 3.0 + shift) * 0.5 + 0.5;
}

fn lid_trim(at: u32, q: vec3f, n: vec3f, pw: f32, across: vec3f, down: vec3f) -> f32 {
  let kind = u32(paint[at].w) / 10u;
  let view = u32(paint[at].w) % 10u;
  let a = paint[at + 1u];
  let b = paint[at + 2u];
  let limits = paint[at + 3u];
  let soft = pw * 0.6;
  let inside = band(q.y, limits.x, limits.y, soft) * band(q.z, limits.z, limits.w, soft);
  if (inside <= 0.0) { return 0.0; }
  let around = atan2(q.x, -q.z);
  if (kind < 2u) {
    let along = select(q.z / 0.125, around, abs(a.y) > 0.6);
    let phase = along * b.w;
    let sway = select(sin(phase), abs(fract(phase / (2.0 * PI)) - 0.5) * 4.0 - 1.0, kind == 1u);
    let d = dot(vec3f(select(q.x, abs(q.x), a.w > 0.5), q.y, q.z), a.xyz) + b.z * sway;
    return band(d, b.x, b.y, soft) * inside;
  }
  if (kind == 2u) {
    let step_size = 2.0 * PI / b.w;
    let turn = around - radians(a.y);
    let near = turn - step_size * round(turn / step_size);
    let spot = vec2f(near * length(q.xz), (q.y - a.x) / max(length(vec2f(n.x, n.z)), 0.4));
    if (b.w < 1.5 && abs(near) > 1.0) { return 0.0; }
    return (1.0 - smoothstep(-soft, soft, star(spot, b.z))) * inside;
  }
  if (kind == 3u) {
    let place = q.xz / b.z;
    let skew = vec2f(place.x - place.y * 0.57735, place.y * 1.1547);
    let f = fract(skew);
    let half_side = step(1.0, f.x + f.y);
    return step(hash21(floor(skew) * 2.0 + vec2f(half_side, a.x * 3.0)), b.w) * inside;
  }
  if (kind == 11u) {
    let value = lid_flow(q, a.x, b.z, b.w);
    let width = abs(lid_flow(q + across, a.x, b.z, b.w) - value) + abs(lid_flow(q + down, a.x, b.z, b.w) - value);
    return band(value, b.x, b.y + step(0.999, b.y), max(width, 0.004)) * inside;
  }
  var spot = vec2f(0.0);
  var facing = 0.0;
  if (view == 0u) {
    let hand = sign(q.x);
    spot = vec2f((a.x - q.z) * hand, q.y - a.y);
    facing = n.x * hand;
  } else if (view == 1u) {
    spot = vec2f(q.x - a.x, a.y - q.z);
    facing = n.y;
  } else if (view == 2u) {
    spot = vec2f(q.x - a.x, q.y - a.y);
    facing = n.z;
  } else {
    spot = vec2f(a.x - q.x, q.y - a.y);
    facing = -n.z;
  }
  if (facing < 0.25) { return 0.0; }
  spot = vec2f(spot.x * a.z + spot.y * a.w, spot.y * a.z - spot.x * a.w);
  let uv = spot / b.zw;
  if (kind == 4u) { return word(vec2f(uv.x, -uv.y) * 0.5 + 0.5, paint[at + 4u], b.w * 2.0, pw) * inside; }
  if (any(abs(uv) > vec2f(1.05))) { return 0.0; }
  return lid_mark(kind, uv, pw * 0.7 / min(b.z, b.w)) * inside;
}

fn lid(s: ptr<function, Surface>, p: vec3f, n: vec3f, world: vec3f, pixel: f32, concealed: f32) {
  let q = p - vec3f(0.0, 0.748, -0.300);
  let across = dpdx(p);
  let down = dpdy(p);
  let pw = max(pixel, 0.0003);
  let more = paint_slot(2u);
  let first = u32(more.z);
  let count = u32(more.w);
  let fourth = paint_slot(10u).rgb;
  if (concealed > 0.5) {
    let strip = smoothstep(0.029 - pw, 0.029 + pw, q.y - q.z * 0.02);
    (*s).albedo = mix(vec3f(0.006, 0.006, 0.009), vec3f(0.010, 0.011, 0.013), strip);
    (*s).roughness = 0.08;
    (*s).coat = 1.0;
    if (count > 0u) {
      let at = first + (count - 1u) * 5u;
      (*s).albedo = mix((*s).albedo, paint[at].rgb, lid_trim(at, q, n, pw, across, down));
    }
    let tab = band(length(vec2f(q.y - 0.010, q.z + 0.012)), 0.0, 0.0085, pw) * step(0.06, abs(q.x));
    let screw = band(length(vec2f(q.y - 0.010, q.z + 0.012)), 0.0, 0.0045, pw) * step(0.06, abs(q.x));
    (*s).albedo = mix((*s).albedo, vec3f(0.05), tab);
    (*s).albedo = mix((*s).albedo, vec3f(0.45), screw);
    (*s).metallic = screw;
    (*s).roughness = mix((*s).roughness, 0.35, tab);
    return;
  }
  var colour = paint_slot(7u).rgb;
  if (count > 0u) {
    for (var i = 0u; i + 1u < count; i++) {
      let at = first + i * 5u;
      let cover = lid_trim(at, q, n, pw, across, down);
      colour = mix(colour, paint[at].rgb, cover);
      sticker = max(sticker, cover * 0.5);
    }
  } else {
    let second = paint_slot(8u).rgb;
    let third = paint_slot(9u).rgb;
    let style = step(0.5, more.y);
    let sweep = q.z * mix(0.90, 0.60, style) - q.y * mix(0.55, 0.95, style) + abs(q.x) * mix(0.30, 0.65, style);
    colour = mix(colour, second, band(sweep, -0.020, 0.045, pw));
    colour = mix(colour, fourth, band(sweep, 0.045, 0.053, pw));
    colour = mix(colour, third, smoothstep(0.075 - pw, 0.075 + pw, sweep));
    colour = mix(colour, second, band(abs(q.x), 0.012, 0.030, pw) * step(0.03, q.y) * style);
    colour = mix(colour, fourth, band(q.y, -0.072, -0.066, pw));
    colour = mix(colour, third, 1.0 - smoothstep(-0.072 - pw, -0.072 + pw, q.y));
  }
  let rim = smoothstep(-0.108 + pw, -0.108 - pw, q.y);
  (*s).albedo = mix(colour, vec3f(0.012), rim);
  (*s).roughness = mix(0.4, 0.8, rim);
  (*s).coat = 1.0 - rim;
  lacquered(s, p, n, world, pw);
}

fn overall(s: ptr<function, Surface>, p: vec3f, n: vec3f, world: vec3f, pw: f32) {
  let accent = paint_slot(4u).rgb;
  let side = abs(p.x);
  var colour = paint_slot(6u).rgb * 0.85;
  colour = mix(colour, accent, band(side, 0.205, 0.222, pw));
  let weave = woven(p, n, 0.0011) * (1.0 - smoothstep(0.00025, 0.0007, pw));
  let creased = layered_noise(vec2f(p.x * 14.0 + p.y * 9.0, p.z * 16.0 - p.y * 11.0));
  let crease = creases(p * 0.8);
  colour *= mix(0.80, 1.10, creased) * mix(0.50, 1.05, crease);
  let legs = step(p.z, -0.66) * step(p.y, 0.55);
  let felled = max(stitches(side - 0.098, p.z, pw), stitches(side - 0.106, p.z, pw)) * legs;
  colour *= 1.0 - 0.45 * band(side, 0.0965, 0.1075, pw) * legs;
  colour = mix(colour, vec3f(0.34), felled * 0.8);
  (*s).roughness = 0.90;
  var height = creased * 0.0030 + crease * 0.0070;
  let lap = step(-0.62, p.z) * step(p.z, -0.33);
  let over = p.z + 0.40 + side * 0.22;
  let strap = band(over, -0.0255, 0.0255, pw) * lap;
  let webbing = 0.88 + 0.12 * sin(over * 2600.0) * (1.0 - smoothstep(0.0003, 0.0010, pw));
  let sewn = stitches(abs(over) - 0.0205, p.x, pw);
  let sewn_ink = mix(vec3f(0.016, 0.017, 0.020) * webbing, vec3f(0.30), sewn);
  colour = mix(colour, sewn_ink, strap);
  height += strap * 0.0022;
  let buckle = length(vec3f(p.x, p.y - 0.43, p.z + 0.345));
  colour = mix(colour, vec3f(0.42, 0.03, 0.02), 1.0 - smoothstep(0.026 - pw, 0.026 + pw, buckle));
  let collar = smoothstep(0.592 - pw, 0.592 + pw, p.y) * step(side, 0.12);
  colour = mix(colour, vec3f(0.020), collar);
  (*s).albedo = colour * mix(0.86, 1.10, weave);
  (*s).roughness = mix((*s).roughness, 0.62, strap);
  (*s).normal = bump((*s).normal, world, height * (1.0 - smoothstep(0.002, 0.008, pw)));
}

fn glow(heat: f32) -> vec3f {
  let h = clamp(heat, 0.0, 1.2);
  return mix(vec3f(1.5, 0.07, 0.006), vec3f(5.2, 0.86, 0.055), smoothstep(0.35, 1.05, h)) * h * h * smoothstep(0.18, 0.45, h);
}

fn plate(s: ptr<function, Surface>, p: vec3f, n: vec3f, shift: vec2f) {
  let side = sign(p.x);
  let px = coat_at(p) + shift;
  let facing = n.x * side;
  let coat = coat_sample(px, side, smoothstep(0.3, 0.6, facing), 0.0, dpdx(px), dpdy(px), 10.0);
  let info = paint_slot(1u);
  let bare = max(1.0 - smoothstep(0.35, 0.65, coat.a), smoothstep(-0.3, -0.6, facing));
  carbon(s, p, n, 0.7);
  (*s).albedo = mix(coat.rgb, (*s).albedo, bare);
  (*s).roughness = mix(mix(0.52, 0.36, info.x), (*s).roughness, bare);
  (*s).coat = mix(info.x, (*s).coat, bare);
}

struct Tones {
  back: vec3f,
  ink: vec3f,
}

const SIGNS = SIGN_TONES;
const TEAMS = TEAM_TONES;
const TRIMS = TEAM_TRIMS;
const GROUNDS = GROUND_TONES;

fn sign_tones(kind: u32) -> Tones {
  var all = SIGNS;
  return all[min(kind, 15u)];
}

fn team_tones(team: u32) -> Tones {
  var all = TEAMS;
  return all[min(team, 10u)];
}

fn team_trim(team: u32) -> vec3f {
  var all = TRIMS;
  return all[min(team, 10u)];
}

fn dressed(side: f32) -> Tones {
  var dress = team_tones(u32(side));
  let outfit = paint[OWN * HEADER + 16u];
  let bright = dot(dress.back, vec3f(0.2126, 0.7152, 0.0722));
  if (bright > 0.42 && dot(dress.ink, vec3f(0.2126, 0.7152, 0.0722)) < bright) { dress = Tones(dress.ink, dress.back); }
  if (abs(outfit.w - 1.0 - side) < 0.5) { dress.back = outfit.rgb; }
  return dress;
}

fn emblem(s: ptr<function, Surface>, uv: vec2f, world: vec3f) -> f32 {
  let place = uv / vec2f(64.0, 8.0);
  let row = floor(place.y);
  let team = select(row, frame.viewport.w, row > 89.5);
  let at = (place - floor(place) - 0.5) * vec2f(64.0, 8.0);
  var all = GROUNDS;
  var tone = all[min(u32(team), 10u)][u32(place.x) & 3u];
  let printed = place.x >= 4.0;
  if (printed) { tone.w = step(0.30, dot(dressed(team).back, vec3f(0.2126, 0.7152, 0.0722))); }
  let inside = step(vec2f(0.0), at) * step(at, vec2f(1.0));
  let cell = vec2f(0.5, 1.0 / 11.0);
  let art = textureSampleGrad(emblems, tiled, (vec2f(tone.w, team) + clamp(at, vec2f(0.0), vec2f(1.0))) * cell, dpdx(uv) * cell, dpdy(uv) * cell);
  let worn = select(mix(1.0, 0.80, stains(world, 0.8) * 0.5), 1.0, indoors(world));
  (*s).albedo = mix(tone.rgb, art.rgb * 0.86, art.a * inside.x * inside.y) * worn;
  (*s).roughness = 0.42;
  if (!printed) { return 1.0; }
  (*s).albedo = art.rgb * 0.8;
  (*s).roughness = 0.75;
  (*s).occlusion = 0.85;
  return step(0.5, art.a);
}

fn monitor(at: vec2f, kind: u32, seed: f32) -> vec3f {
  let time = frame.options.z;
  let thin = max(fwidth(at.y), 0.004);
  let base = vec3f(0.012, 0.018, 0.030);
  if (kind == 1u) {
    let row = floor(at.y / 0.052);
    let line = abs(fract(at.y / 0.052) - 0.5) * 2.0;
    let shown = 1.0 - smoothstep(0.55 - thin * 6.0, 0.55 + thin * 6.0, line);
    let first = band(at.x, 0.03, 0.06, thin);
    let name = band(at.x, 0.08, 0.17, thin) * step(0.28, noise(vec2f(at.x * 90.0, row * 7.0)));
    let lap = band(at.x, 0.24, 0.40, thin) * step(0.30, noise(vec2f(at.x * 70.0 + floor(time * 0.7), row * 13.0)));
    let gap = band(at.x, 0.46, 0.46 + 0.10 * hash21(vec2f(row, seed)) + 0.06, thin) * step(0.30, noise(vec2f(at.x * 70.0, row * 23.0)));
    let tint = mix(vec3f(0.95, 0.25, 0.05), vec3f(0.10, 0.50, 1.30), hash21(vec2f(row, 3.0)));
    let best = select(vec3f(0.75), vec3f(0.10, 1.10, 0.25), hash21(vec2f(row, floor(time * 0.3))) > 0.82);
    return base + shown * (tint * first * 1.4 + vec3f(0.85) * name + best * lap + vec3f(0.62, 0.55, 0.10) * gap);
  }
  if (kind == 2u) {
    var away = 9.0;
    var a = frame.outline[31].zw;
    for (var k = 0; k < 64; k++) {
      let pair = frame.outline[k / 2];
      let b = select(pair.xy, pair.zw, k % 2 == 1);
      let along = b - a;
      away = min(away, distance(at, a + along * clamp(dot(at - a, along) / max(dot(along, along), 1e-9), 0.0, 1.0)));
      a = b;
    }
    var light = base + vec3f(0.75) * (1.0 - smoothstep(0.003 + thin * 0.5, 0.004 + thin * 1.5, away));
    for (var k = 0; k < 24; k++) {
      let car = frame.dots[k];
      if (car.w < 0.5) { break; }
      let tint = team_tones(u32(car.z)).back * 1.6 + vec3f(0.05);
      light = mix(light, tint, 1.0 - smoothstep(0.010, 0.012 + thin, distance(at, car.xy)));
    }
    return light;
  }
  if (kind == 3u) {
    let cell = vec2f(at.x / 0.21, at.y / 0.25);
    let inner = abs(fract(cell) - 0.5) * 2.0;
    let box = (1.0 - smoothstep(0.72, 0.76, inner.x)) * (1.0 - smoothstep(0.66, 0.72, inner.y));
    let heat = hash21(floor(cell) + seed) * 0.7 + 0.15 + 0.05 * sin(time * 0.8 + cell.x);
    let level = 1.0 - smoothstep(heat - 0.02, heat + 0.02, fract(cell.y));
    let tint = mix(vec3f(0.08, 0.75, 0.30), vec3f(1.30, 0.45, 0.04), smoothstep(0.45, 0.80, heat));
    return base + box * (vec3f(0.05, 0.06, 0.08) + tint * level * 0.55);
  }
  let x = at.x * 9.0;
  let wave = 0.24 + 0.13 * noise(vec2f(x + time * 0.5, seed * 40.0)) + 0.10 * sin(x * 1.3 + seed * 20.0 + time * 0.3);
  let other = 0.42 + 0.16 * noise(vec2f(x * 2.3 + time * 0.5, seed * 90.0));
  let lines = 1.0 - smoothstep(thin, thin * 2.5, abs(fract(at.y * 8.0) - 0.5) / 8.0);
  var light = base + vec3f(0.03) * lines;
  light += vec3f(1.6, 0.42, 0.05) * (1.0 - smoothstep(thin, thin * 2.5, abs(at.y - wave)));
  return light + vec3f(0.10, 0.75, 1.6) * (1.0 - smoothstep(thin, thin * 2.5, abs(at.y - other)));
}

fn sign_art(kind: f32, uv: vec2f, pw: f32) -> vec3f {
  let tones = sign_tones(u32(kind));
  let text = decal(uv, row_cell(kind, 0.0, 2048.0));
  var back = tones.back;
  let style = u32(kind) % 4u;
  let reach = uv.x * 13.3 + (1.0 - uv.y) * 0.55;
  if (style == 1u && u32(kind) != 9u) {
    back = mix(back, tones.ink, max(band(reach, 0.75, 1.05, pw), band(reach, 12.7, 13.0, pw)));
  } else if (style == 2u) {
    back = mix(back, tones.ink, band(uv.y, 0.90, 0.95, pw * 1.2) * 0.9);
  } else if (style == 3u) {
    back = mix(back, back * 0.55, smoothstep(9.0 - pw, 9.0 + pw, reach + sin(uv.y * 3.0) * 0.4));
  }
  return mix(back, tones.ink, text);
}

fn shirt_colour(pick: f32, value: f32) -> vec3f {
  let k = i32(pick * 16.0);
  var colour = vec3f(0.44, 0.435, 0.42);
  if (k == 0 || k == 1 || k == 2) { colour = vec3f(0.018, 0.019, 0.022); }
  else if (k == 3 || k == 4) { colour = vec3f(0.012, 0.022, 0.075); }
  else if (k == 5 || k == 6) { colour = vec3f(0.27, 0.026, 0.020); }
  else if (k == 7) { colour = vec3f(0.17, 0.175, 0.18); }
  else if (k == 8) { colour = vec3f(0.05, 0.10, 0.20); }
  else if (k == 9) { colour = vec3f(0.36, 0.15, 0.03); }
  else if (k == 10) { colour = vec3f(0.035, 0.075, 0.035); }
  else if (k == 11) { colour = vec3f(0.32, 0.26, 0.19); }
  else if (k == 12) { colour = vec3f(0.09, 0.22, 0.42); }
  return colour * mix(0.65, 1.1, value);
}

fn stains(world: vec3f, height: f32) -> f32 {
  let along = world.x + world.z;
  let streak = noise(vec2f(along * 2.6, world.y * 0.35)) * 0.6 + noise(vec2f((world.x - world.z) * 9.0, world.y * 0.8)) * 0.4;
  let foot = (1.0 - smoothstep(0.0, 0.45, height + (noise(vec2f(along * 1.9, 5.0)) - 0.5) * 0.3)) * 0.85;
  let drips = smoothstep(0.62, 0.80, noise(vec2f(along * 14.0, world.y * 0.5))) * smoothstep(0.35, 0.65, noise(vec2f(along * 0.6, 8.0))) * 0.6;
  return clamp(max(streak * streak * 1.1, drips) + foot, 0.0, 1.0);
}

fn scrapes(uv: vec2f, low: f32, high: f32) -> vec2f {
  let zone = smoothstep(0.60, 0.78, noise(vec2f(uv.x * 0.045, 31.0)) * 0.75 + noise(vec2f(uv.x * 0.35, 12.0)) * 0.25);
  let height = band(uv.y + (noise(vec2f(uv.x * 0.5, 3.0)) - 0.5) * 0.25, low, high, 0.06);
  let tilt = uv.y + sin(uv.x * 0.21) * 0.10 + noise(vec2f(uv.x * 0.11, 40.0)) * 0.3;
  let texel = max(fwidth(uv.y), 1e-4);
  let grime = noise(vec2f(uv.x * 0.21, tilt * 9.0)) * 0.6 + noise(vec2f(uv.x * 0.9, tilt * 34.0)) * 0.4;
  let rubber = smoothstep(0.42, 0.95, grime) * mix(0.6, 1.0, noise(uv * vec2f(5.0, 23.0)));
  let scratch = smoothstep(0.80, 0.88, noise(vec2f(uv.x * 0.8 + 9.0, tilt * 110.0))) * (1.0 - smoothstep(0.002, 0.006, texel));
  return vec2f(rubber * 0.75, scratch * 0.6) * zone * height;
}

fn ring_noise(round: f32, x: f32, cells: f32, scale: f32) -> f32 {
  let at = vec2f(round * cells, x * scale + 200.0);
  let i = floor(at);
  let f = fract(at);
  let u = f * f * (3.0 - 2.0 * f);
  let left = i.x - cells * floor(i.x / cells);
  let next = (left + 1.0) - cells * floor((left + 1.0) / cells);
  let low = mix(hash21(vec2f(left, i.y)), hash21(vec2f(next, i.y)), u.x);
  let high = mix(hash21(vec2f(left, i.y + 1.0)), hash21(vec2f(next, i.y + 1.0)), u.x);
  return mix(low, high, u.y);
}

fn crossed(round: f32, x: f32, cells: f32, scale: f32) -> f32 {
  let one = ring_noise(round + x * 0.37, x + 0.31, cells, scale);
  let two = ring_noise(round - x * 0.52, x + 0.77, floor(cells * 0.83), scale * 1.13);
  return clamp(0.5 + (one + two - 1.0) * 0.72, 0.0, 1.0);
}

fn tyre_wear(round: f32, x: f32, shoulder: f32, spin: f32, texel: f32, age: f32) -> vec3f {
  let sharp = 1.0 - spin;
  let fine = (1.0 - smoothstep(0.0004, 0.0016, texel)) * sharp;
  let medium = (1.0 - smoothstep(0.0015, 0.0050, texel)) * sharp;
  let coarse = 1.0 - smoothstep(0.0025, 0.0080, texel);
  let grit = crossed(round, x, 1600.0, 720.0);
  let pebble = crossed(round, x, 560.0, 250.0);
  let patches = ring_noise(round, x, 9.0, 11.0) * 0.6 + ring_noise(round, x, 34.0, 26.0) * 0.4;
  let sway = (ring_noise(round, x + 0.4, 120.0, 38.0) - 0.5) * 0.0040 + (pebble - 0.5) * 0.0016;
  let ripple = ring_noise(round + x * 0.07 + sway, x, 420.0, 40.0) * 0.6 + ring_noise(round - x * 0.13 + sway * 1.4, x + 0.2, 690.0, 74.0) * 0.4;
  let torn = smoothstep(0.42, 0.88, ripple) * smoothstep(0.34, 0.80, patches + shoulder * 0.26 + (age - 0.6) * 0.34) * mix(0.25, 1.35, age);
  let crumb_noise = crossed(round + sway * 0.7, x + (grit - 0.5) * 0.0012, 330.0, 150.0);
  let crumbs = smoothstep(0.93 - shoulder * 0.10 - age * 0.20, 1.12 - shoulder * 0.08 - age * 0.17, crumb_noise);
  let lines = noise(vec2f(x * 620.0 + 300.0, 7.0)) * 0.6 + noise(vec2f(x * 240.0 + 90.0, 3.0)) * 0.4;
  let bands = noise(vec2f(x * 46.0 + 40.0, 11.0));
  let smear = ring_noise(round, x, 7.0, 60.0);
  var height = (grit - 0.5) * 0.00035 * fine + (pebble - 0.5) * 0.0008 * medium;
  height += (torn * 0.0010 + crumbs * 0.0009) * medium + (lines - 0.5) * 0.00018 * coarse * mix(0.35, 1.0, spin);
  var pale = mix(0.10, 0.34, age) + (bands - 0.5) * 0.08 + (lines - 0.5) * 0.14 * coarse + shoulder * 0.16;
  pale += mix((patches - 0.5) * 0.55 + (pebble - 0.5) * 0.40 * medium + (grit - 0.5) * 0.35 * fine, (smear - 0.5) * 0.08, spin);
  pale += torn * 0.24 * sharp - crumbs * 0.45 * sharp;
  let polish = clamp(0.22 + bands * 0.22 + (lines - 0.5) * 0.18 + crumbs * 0.6 * sharp - torn * 0.5 * sharp, 0.0, 1.0);
  return vec3f(height, clamp(pale, 0.0, 1.0), polish);
}

fn tread(round: f32, x: f32, deep: bool, texel: f32, spin: f32) -> f32 {
  let wide = max(texel * 0.8, 0.0006);
  let away = abs(x);
  var cut = 1.0 - smoothstep(0.0042, 0.0042 + wide, abs(away - select(0.050, 0.034, deep)));
  let count = select(46.0, 34.0, deep);
  let slant = fract(round * count + away * select(9.0, 14.0, deep) + select(0.0, 0.5, x > 0.0));
  let share = select(0.13, 0.20, deep);
  let blur = clamp(wide * count / 2.23, 0.004, 0.5);
  let channel = (1.0 - smoothstep(share - blur, share + blur, abs(slant - 0.5) * 2.0)) * smoothstep(0.010, 0.016, away);
  cut = max(cut, mix(channel, share * 0.8, max(spin, smoothstep(0.006, 0.020, texel))));
  return cut;
}

struct Shaded {
  surface: Surface,
  alpha: f32,
}

fn is_limestone() -> bool {
  return frame.runoff.w < -0.5;
}

fn limestone(seed: f32) -> vec3f {
  return mix(vec3f(0.47, 0.37, 0.235), vec3f(0.60, 0.51, 0.37), hash21(vec2f(seed, 27.0))) * mix(0.82, 1.08, hash21(vec2f(seed, 63.0)));
}

fn plaster_tone(seed: f32) -> vec3f {
  if (is_limestone()) { return limestone(seed); }
  let tones = array<vec3f, 8>(
    vec3f(0.62, 0.55, 0.42), vec3f(0.66, 0.60, 0.50), vec3f(0.60, 0.45, 0.32), vec3f(0.68, 0.65, 0.60),
    vec3f(0.64, 0.50, 0.40), vec3f(0.62, 0.53, 0.33), vec3f(0.70, 0.68, 0.64), vec3f(0.55, 0.42, 0.34));
  return tones[u32(seed) % 8u] * mix(0.88, 1.06, hash21(vec2f(seed, 3.0)));
}

fn render_tone(seed: f32) -> vec3f {
  let tones = array<vec3f, 7>(
    vec3f(0.70, 0.67, 0.60), vec3f(0.69, 0.60, 0.44), vec3f(0.68, 0.51, 0.39), vec3f(0.71, 0.70, 0.67),
    vec3f(0.70, 0.62, 0.36), vec3f(0.66, 0.45, 0.33), vec3f(0.70, 0.64, 0.54));
  return tones[u32(hash21(vec2f(seed, 17.0)) * 6.999)] * mix(0.94, 1.04, hash21(vec2f(seed, 31.0)));
}

fn modern_tone(seed: f32) -> vec3f {
  return select(select(render_tone(seed), limestone(seed + 7.0), is_limestone()), mix(plaster_tone(seed), vec3f(0.66, 0.62, 0.55), 0.5), hash21(vec2f(seed, 11.0)) > 0.55);
}

fn shutter_tone(seed: f32) -> vec3f {
  if (is_limestone()) { return limestone(seed) * 0.80; }
  return array<vec3f, 6>(vec3f(0.045, 0.13, 0.085), vec3f(0.11, 0.18, 0.21), vec3f(0.20, 0.115, 0.065), vec3f(0.36, 0.35, 0.32), vec3f(0.05, 0.09, 0.055), vec3f(0.16, 0.20, 0.19))[u32(seed) % 6u];
}

fn neon(s: ptr<function, Surface>, uv: vec2f) {
  let code = floor(uv.x / 64.0);
  let bay = uv.x - code * 64.0;
  let seed = floor(code / 4.0);
  let floors = floor(uv.y / 128.0);
  let level = uv.y - floors * 128.0 - 8.0;
  if (seed > 63.5 || level < 0.0) { return; }
  let pw = max(vec2f(fwidth(uv.x), fwidth(uv.y)), vec2f(0.002));
  let hues = array<vec3f, 7>(vec3f(1.0, 0.05, 0.42), vec3f(0.03, 0.55, 1.0), vec3f(1.0, 0.46, 0.05), vec3f(0.42, 0.07, 1.0), vec3f(1.0, 0.05, 0.03), vec3f(0.04, 0.95, 0.55), vec3f(1.0, 0.72, 0.30));
  let first = hues[u32(seed) % 7u];
  let poster = floor(bay / 6.0) + code * 13.0 + floor(frame.options.z / 9.0 + seed * 0.37) * 5.0;
  let bright = hues[u32(hash21(vec2f(poster, seed + 11.0)) * 6.99)];
  let ground = hues[u32(hash21(vec2f(poster, seed + 17.0)) * 6.99)] * mix(0.08, 0.45, hash21(vec2f(poster, 5.0)));
  let other = hues[(u32(seed) * 3u + 2u) % 7u];
  let glazing = array<vec3f, 4>(vec3f(0.090, 0.058, 0.026), vec3f(0.030, 0.034, 0.042), vec3f(0.075, 0.030, 0.022), vec3f(0.034, 0.050, 0.060));
  (*s).albedo = mix((*s).albedo, glazing[u32(seed * 1.7) % 4u], 0.72);
  (*s).emission *= vec3f(0.55, 0.46, 0.36);
  let power = 0.12 + frame.lens.w * 0.55;
  let time = frame.options.z;
  let gap = 5.0 + f32(u32(seed) % 4u) * 2.0;
  let fin = band(fract(bay / gap) * gap, 0.0, 0.10, pw.x) * 0.10 / max(0.10, pw.x);
  let run = 0.45 + 0.55 * smoothstep(0.2, 0.8, sin(level * 0.35 - time * 1.6 + seed) * 0.5 + 0.5);
  var glow = first * fin * run * step(1.0, level);
  let crown = max(band(level, floors - 0.40, floors - 0.16, pw.y), band(level, floors - 1.30, floors - 1.18, pw.y) * 0.7);
  glow += other * crown * 1.3;
  let block = floor(bay / 6.0);
  let place = vec2f(fract(bay / 6.0) * 6.0, level);
  if (hash21(vec2f(block, seed + 3.0)) > 0.45) {
    let tall = min(1.6 + floor(hash21(vec2f(block, seed + 5.0)) * 4.0), floors - 1.5);
    let inside = band(place.x, 0.5, 5.5, pw.x) * band(place.y, 1.05, 1.05 + tall, pw.y);
    let rim = inside - band(place.x, 0.62, 5.38, pw.x) * band(place.y, 1.15, 0.95 + tall, pw.y);
    let at = vec2f((place.x - 3.0) / 2.5, (place.y - 1.05) / tall * 2.0 - 1.0);
    let pick = hash21(vec2f(block, floor(time / 6.0) + seed));
    let ring = 0.5 + 0.5 * sin(length(at * vec2f(1.6, 1.0)) * 9.0 - time * 3.0);
    let bars = step(0.35, fract((at.x + at.y * 0.6) * 1.4 - time * 0.35));
    let wash = 0.5 + 0.5 * sin(at.y * 2.4 + time * 0.8 + pick * 6.0);
    let spin = atan2(at.y, at.x * 1.6);
    let far_out = length(at * vec2f(1.6, 1.0));
    let kind = u32(hash21(vec2f(poster * 1.7, seed + 23.0)) * 7.99);
    var show = wash;
    if (kind == 0u) { show = bars; }
    else if (kind == 1u) { show = ring * smoothstep(1.7, 0.6, far_out); }
    else if (kind == 2u) { 
      let card = vec2f(fract(at.x * 1.5 + 0.5) - 0.5, at.y);
      let suit = abs(card.x) * 2.6 + abs(card.y) * 0.95;
      let lit = step(fract(floor(at.x * 1.5 + 0.5) * 0.37 + time * 0.25), 0.72);
      show = (step(suit, 0.72) - step(suit, 0.60) + step(suit, 0.44)) * mix(0.35, 1.0, lit);
    }
    else if (kind == 3u) { show = step(at.y * 0.5 + 0.5, 0.2 + 0.7 * noise(vec2f(floor(at.x * 7.0) * 3.1, time * 1.4))) * step(0.18, fract(at.x * 7.0)); }
    else if (kind == 4u) {
      let letter = vec2f(at.x * 2.6, at.y * 1.8);
      let cut = step(0.40, hash21(floor(vec2f(letter.x * 3.0, letter.y * 3.0)) + poster)) * step(0.14, fract(letter.x));
      show = cut * step(abs(letter.y), 0.95) * step(abs(letter.x), 2.1);
    }
    else if (kind == 5u) { show = smoothstep(0.62, 0.58, length(at * vec2f(1.6, 1.0) - vec2f(0.0, 0.1))) * step(0.14, fract((at.y - at.x * 0.1) * 4.5)); }
    else if (kind == 6u) { show = smoothstep(0.05, 0.0, abs(at.y - 0.55 * sin(at.x * 5.0 + time))) + smoothstep(0.05, 0.0, abs(at.y - 0.35 * sin(at.x * 7.0 - time * 1.3 + 1.0))); }
    let art = mix(ground, mix(bright, vec3f(1.0, 0.95, 0.88), 0.45 * step(5.5, f32(kind)) + 0.25 * step(0.5, pick)), clamp(show, 0.0, 1.0));
    (*s).albedo = mix((*s).albedo, vec3f(0.012), inside);
    (*s).emission *= 1.0 - inside;
    (*s).coat *= 1.0 - inside * 0.7;
    glow = mix(glow, art * mix(0.24, 0.40, wash), inside) + vec3f(1.0, 0.86, 0.62) * max(rim, 0.0) * step(0.4, fract((place.x + place.y) * 2.0 - time * 1.5));
  }
  (*s).emission += glow * power;
}

fn window_glass(s: ptr<function, Surface>, cell: vec2f, seed: f32, at: vec2f, n: vec3f) {
  let pick = hash21(cell + seed * 7.0);
  let curtain = step(0.45, pick) * smoothstep(0.10 + pick * 0.25, 0.13 + pick * 0.25, abs(at.x - 0.5) * 2.0);
  let lit = step(0.64, hash21(cell * 1.7 + seed + 4.0) * 0.45 + hash21(vec2f(floor(cell.x / 6.0), cell.y) + seed * 3.0) * 0.40 + noise(vec2f(cell.x * 0.13, cell.y * 0.21) + seed) * 0.30);
  let use_of = hash21(cell * 2.3 + seed + 9.0);
  let room = mix(vec3f(0.012, 0.013, 0.014), vec3f(0.20, 0.185, 0.16), curtain * 0.7);
  let blind = step(1.0 - min(hash21(cell + 12.0) * 1.15, 1.0), at.y) * step(0.50, use_of);
  let slat = mix(0.86, mix(0.70, 1.0, smoothstep(0.15, 0.5, abs(fract(at.y * 26.0) - 0.5))), exp(-fwidth(at.y) * 60.0));
  let cover = mix(vec3f(0.52, 0.51, 0.48), vec3f(0.46, 0.41, 0.33), step(0.6, hash21(vec2f(seed, 53.0)))) * slat;
  (*s).albedo = mix(room, cover, blind * 0.92);
  (*s).roughness = mix(0.05, 0.45, blind);
  (*s).coat = 1.0 - blind * 0.7;
  let lean = (vec3f(hash21(cell + 1.0), hash21(cell + 2.0), hash21(cell + 3.0)) - 0.5) * 0.012;
  (*s).normal = normalize(n + lean);
  let warm = mix(vec3f(1.0, 0.62, 0.30), vec3f(0.95, 0.85, 0.70), hash21(cell + 6.0));
  let near = exp(-fwidth(at.x) * 5.0);
  let shelf = step(at.y, 0.18 + 0.30 * hash21(vec2f(floor(at.x * 4.0) + cell.x * 5.0, cell.y + seed)));
  let lamp = exp(-length((at - vec2f(0.25 + 0.5 * use_of, 0.62)) * vec2f(3.0, 4.0)));
  let ceiling = mix(0.45, 1.15, smoothstep(0.15, 0.85, at.y));
  let inside = mix(1.0, (ceiling + lamp * 1.6) * mix(1.0, 0.30, shelf) * mix(1.0, 0.42, blind), near);
  let telly = step(0.93, use_of);
  let shine = mix(warm, vec3f(0.30, 0.48, 0.95) * mix(0.5, 1.1, noise(vec2f(frame.options.z * 2.3, use_of * 90.0))), telly);
  let bright = hash21(cell + 8.0) * hash21(cell + 8.5);
  let strength = mix(mix(0.035, 0.30, bright * bright + 0.05), mix(0.05, 0.36, bright + 0.18), near);
  let shut = (1.0 - lit) * step(0.35, use_of) * 0.012;
  (*s).emission = (shine * lit * strength * inside * mix(1.0, 0.55, curtain) + vec3f(0.55, 0.62, 0.75) * shut) * frame.lens.w;
}

fn terraced(s: ptr<function, Surface>, cell: vec2f, at: vec2f, seed: f32, wall: vec3f, n: vec3f, pw: vec2f, slide: vec2f, detail: f32) {
  let kind = u32(seed) % 3u;
  let blank = step(hash21(vec2f(cell.x, seed + 40.0)), 0.17);
  let deep = at - slide * 0.38 * detail;
  let opening = band(at.y, 0.0, 0.90, pw.y) * (1.0 - blank);
  let pier = 1.0 - band(at.x, 0.07, 0.93, pw.x);
  var glass = plain_surface(n);
  window_glass(&glass, cell, seed + 90.0, deep, n);
  let mullion = 1.0 - smoothstep(0.012, 0.012 + pw.x * 1.5, abs(fract(deep.x * 3.0) - 0.5) / 3.0);
  let inner = max(1.0 - band(deep.y, 0.02, 0.78, pw.y), 1.0 - band(deep.x, 0.10, 0.90, pw.x));
  var colour = mix(glass.albedo, vec3f(0.42, 0.41, 0.39), mullion * 0.8);
  colour = mix(colour, wall * 0.80, inner);
  let shaded = mix(0.42, 0.90, smoothstep(0.95, 0.40, at.y));
  let share = opening * (1.0 - pier * select(0.55, 1.0, kind == 2u));
  (*s).albedo = mix((*s).albedo, colour * mix(1.0, shaded, inner), share);
  (*s).occlusion = min((*s).occlusion, mix(1.0, shaded, share));
  let clear = share * (1.0 - inner) * (1.0 - mullion);
  (*s).roughness = mix((*s).roughness, glass.roughness, clear);
  (*s).coat = clear * 0.8;
  (*s).emission = glass.emission * clear;
  let rail = band(at.y, 0.0, 0.33, pw.y) * (1.0 - blank);
  if (kind == 0u) {
    (*s).albedo = mix((*s).albedo, wall * 1.04, rail);
    (*s).roughness = mix((*s).roughness, 0.8, rail);
    (*s).occlusion = mix((*s).occlusion, 1.0, rail);
    (*s).coat *= 1.0 - rail;
    (*s).emission *= 1.0 - rail;
  } else if (kind == 1u) {
    (*s).albedo = mix((*s).albedo, vec3f(0.33, 0.41, 0.42), rail * 0.62);
    (*s).coat = max((*s).coat, rail * 0.8);
    (*s).albedo = mix((*s).albedo, vec3f(0.55), band(at.y, 0.315, 0.345, pw.y));
  } else {
    let slats = mix(0.62, smoothstep(0.30, 0.45, abs(fract(at.y * 18.0) - 0.5) * 2.0), exp(-pw.y * 40.0));
    (*s).albedo = mix((*s).albedo, vec3f(0.66, 0.66, 0.64), rail * slats);
    (*s).coat *= 1.0 - rail * slats;
    (*s).emission *= 1.0 - rail * slats;
  }
  let own = hash21(cell + vec2f(seed, 71.0));
  let tall = 0.33 + 0.15 * noise(vec2f(at.x * 11.0 + own * 30.0, seed)) + 0.05 * noise(vec2f(at.x * 37.0, own * 9.0));
  let bed = step(own, 0.26) * band(at.x, 0.10, mix(0.45, 0.92, hash21(cell + 13.0)), pw.x) * band(at.y, 0.27, tall, pw.y) * (1.0 - blank);
  (*s).albedo = mix((*s).albedo, mix(vec3f(0.030, 0.065, 0.018), vec3f(0.075, 0.125, 0.035), noise(at * vec2f(60.0, 60.0) + own * 40.0)), bed);
  (*s).roughness = mix((*s).roughness, 0.9, bed);
  (*s).coat *= 1.0 - bed;
  let slab_edge = 1.0 - band(at.y, 0.0, 0.935, pw.y);
  (*s).albedo = mix((*s).albedo, vec3f(0.68, 0.67, 0.64) * mix(0.96, 1.04, own), slab_edge);
  (*s).occlusion = mix((*s).occlusion, 1.0, slab_edge);
}

fn crescent(at: vec2f, centre: vec2f, size: f32) -> f32 {
  let whole = step(length(at - centre), size);
  return whole * step(size * 0.80, length(at - centre - vec2f(size * 0.36, 0.0)));
}

fn cloth(nation: u32, at: vec2f) -> vec3f {
  let red = vec3f(0.46, 0.012, 0.022);
  let white = vec3f(0.68);
  let p = vec2f(at.x * 1.5, at.y);
  switch nation {
    case 1u: {
      let band_colour = select(select(vec3f(0.02, 0.23, 0.08), red, at.y > 0.333), vec3f(0.0, 0.20, 0.42), at.y > 0.667);
      let star = step(length(p - vec2f(0.86, 0.5)), 0.05);
      return mix(band_colour, white, max(crescent(p, vec2f(0.72, 0.5), 0.13), star));
    }
    case 2u: {
      let stripe = step(0.5, fract(at.y * 6.5));
      if (at.x < 0.42 && at.y > 0.46) {
        let grid = fract(vec2f(at.x / 0.42 * 6.0, (at.y - 0.46) / 0.54 * 5.0)) - 0.5;
        return mix(vec3f(0.012, 0.022, 0.11), white, step(length(grid), 0.26));
      }
      return mix(white, red, 1.0 - stripe);
    }
    case 3u: {
      if (at.y < 0.5) { return white; }
      let q = p - vec2f(0.44, 0.75);
      let turn = atan2(q.y, q.x);
      let stars = step(abs(length(q) - 0.075), 0.022) * step(0.55, cos(turn * 5.0));
      return mix(red, white, max(crescent(p, vec2f(0.28, 0.75), 0.15), stars));
    }
    case 4u: {
      let script = step(abs(at.y - 0.62), 0.13) * step(abs(at.x - 0.5), 0.33) * step(0.45, noise(vec2f(at.x * 38.0, at.y * 11.0)));
      let sword = step(abs(at.y - 0.32), 0.018) * step(abs(at.x - 0.5), 0.26);
      return mix(vec3f(0.0, 0.115, 0.045), white, max(script, sword));
    }
    case 5u: {
      let crest = step(length((p - vec2f(0.52, 0.5)) * vec2f(1.2, 1.0)), 0.13);
      let gold = mix(vec3f(0.72, 0.42, 0.01), vec3f(0.36, 0.09, 0.04), crest * 0.8);
      return select(red, gold, abs(at.y - 0.5) < 0.25);
    }
    default: { return select(white, red, at.y > 0.5); }
  }
}

fn festoon(s: ptr<function, Surface>, uv: vec2f, n: vec3f) {
  let night = clamp(frame.lens.w / 3.0, 0.0, 1.0);
  let turn = fract(uv.x * 2.0 - frame.options.z * 0.02) * 6.2832;
  let party = 0.5 + 0.5 * cos(vec3f(turn, turn - 2.09, turn + 2.09));
  let glow = mix(vec3f(1.0, 0.86, 0.66), mix(party, vec3f(0.35, 0.10, 1.0), 0.35), step(0.5, uv.y));
  (*s).albedo = vec3f(0.62, 0.62, 0.61);
  (*s).roughness = 0.45;
  (*s).normal = n;
  (*s).emission = glow * night * mix(1.6, 3.4, step(0.5, uv.y));
}

const NEON_HUES = array<vec3f, 6>(vec3f(1.0, 0.10, 0.46), vec3f(0.08, 0.52, 1.0), vec3f(1.0, 0.46, 0.08), vec3f(0.50, 0.14, 1.0), vec3f(1.0, 0.13, 0.08), vec3f(0.10, 0.95, 0.60));

fn tube(distance: f32, pw: f32) -> vec2f {
  let core = (1.0 - smoothstep(0.022, 0.034 + pw, distance)) * 0.034 / (0.034 + pw * 0.5);
  return vec2f(core, exp(-max(distance, 0.0) * 7.0));
}

fn tube_letter(p: vec2f, code: u32) -> f32 {
  let ends = array<vec4f, 12>(vec4f(-1.0, 1.0, 1.0, 1.0), vec4f(-1.0, -1.0, 1.0, -1.0), vec4f(-1.0, 0.0, -1.0, 1.0), vec4f(-1.0, -1.0, -1.0, 0.0), vec4f(1.0, 0.0, 1.0, 1.0), vec4f(1.0, -1.0, 1.0, 0.0), vec4f(-1.0, 0.0, 1.0, 0.0), vec4f(0.0, -1.0, 0.0, 1.0), vec4f(-1.0, 1.0, 1.0, -1.0), vec4f(-1.0, 1.0, 0.0, 0.0), vec4f(0.0, 0.0, 1.0, 1.0), vec4f(0.0, 0.0, 1.0, -1.0));
  let half_size = vec2f(0.19, 0.31);
  var near = 9.0;
  for (var k = 0u; k < 12u; k++) {
    if (((code >> k) & 1u) == 0u) { continue; }
    let a = ends[k].xy * half_size;
    let along = ends[k].zw * half_size - a;
    near = min(near, distance(p, a + along * clamp(dot(p - a, along) / dot(along, along), 0.0, 1.0)));
  }
  return near;
}

fn neon_sign(s: ptr<function, Surface>, uv: vec2f, n: vec3f) {
  let kind = min(u32(uv.x / 8.0), 5u);
  let hue = NEON_HUES[kind];
  let p = vec2f(uv.x - f32(kind) * 8.0 - 2.4, uv.y - 1.0);
  let pw = fwidth(uv.y);
  let q = abs(p) - vec2f(1.94, 0.56);
  let ring = abs(length(max(q, vec2f(0.0))) + min(max(q.x, q.y), 0.0) - 0.24);
  let words = array<array<u32, 6>, 6>(
    array<u32, 6>(15u, 125u, 103u, 128u, 316u, 63u),
    array<u32, 6>(124u, 63u, 129u, 79u, 14u, 0u),
    array<u32, 6>(1596u, 63u, 129u, 79u, 14u, 0u),
    array<u32, 6>(103u, 125u, 14u, 63u, 63u, 316u),
    array<u32, 6>(93u, 125u, 14u, 125u, 15u, 79u),
    array<u32, 6>(93u, 63u, 3084u, 79u, 2141u, 0u));
  let count = select(6.0, 5.0, words[kind][5] == 0u);
  let mirrored = dpdx(uv.x) * dpdy(uv.y) - dpdy(uv.x) * dpdx(uv.y) > 0.0;
  let along = select(p.x, -p.x, mirrored) / 0.56 + count * 0.5;
  let place = clamp(floor(along), 0.0, count - 1.0);
  let letter = tube_letter(vec2f((along - place - 0.5) * 0.56, p.y), words[kind][u32(place)]);
  let chase = 0.55 + 0.45 * step(0.25, fract(frame.options.z * 0.35 - place * 0.12));
  let outline = tube(ring, pw);
  let figure = tube(letter, pw) * chase;
  let night = clamp(frame.lens.w / 3.0, 0.0, 1.0);
  (*s).albedo = vec3f(0.018, 0.019, 0.022) + vec3f(0.35) * max(outline.x, figure.x);
  (*s).roughness = 0.4;
  (*s).normal = n;
  (*s).emission = ((hue + vec3f(0.35)) * outline.x * 5.0 + hue * outline.y * 0.8 + vec3f(1.0, 0.92, 0.84) * figure.x * 4.0 + hue * figure.y * 0.6) * mix(0.06, 1.0, night);
}

fn lit_globe(s: ptr<function, Surface>, uv: vec2f, n: vec3f) {
  let time = frame.options.z;
  let pw = max(fwidth(uv.x) * 480.0, fwidth(uv.y) * 160.0);
  let puck = length(fract(uv * vec2f(480.0, 160.0)) - 0.5);
  let dot_mask = mix(1.0 - smoothstep(0.26, 0.34, puck), 0.30, smoothstep(0.25, 0.8, pw));
  let round_trip = vec2f(cos(uv.x * 6.2832), sin(uv.x * 6.2832)) * 1.9;
  let swirl = mix(layered_noise(round_trip + vec2f(uv.y * 3.1 + 7.0, time * 0.05)), layered_noise(round_trip.yx * 1.3 + vec2f(time * 0.04, uv.y * 4.3 + 19.0)), 0.5);
  let wave = 0.5 + 0.5 * sin(uv.x * 25.13 + swirl * 8.0 + time * 0.35);
  var glow = mix(vec3f(0.90, 0.02, 0.05), vec3f(0.95, 0.55, 0.05), wave);
  glow = mix(glow, vec3f(0.08, 0.18, 0.95), smoothstep(0.45, 0.75, swirl));
  glow = mix(glow, vec3f(0.95, 0.95, 1.0), smoothstep(0.92, 1.0, wave) * 0.8);
  let night = clamp(frame.lens.w / 3.0, 0.0, 1.0);
  (*s).albedo = mix(vec3f(0.030, 0.032, 0.036), vec3f(0.075, 0.078, 0.085), dot_mask);
  (*s).roughness = 0.35;
  (*s).normal = n;
  (*s).emission = glow * dot_mask * mix(0.55, 2.6, night);
}

fn flame_wall(s: ptr<function, Surface>, uv: vec2f, world: vec3f, n: vec3f) {
  let time = frame.options.z;
  let grid = vec2f(uv.x * 72.0, uv.y * 46.0);
  let cell = floor(grid);
  let at = fract(grid);
  let pw = max(vec2f(fwidth(grid.x), fwidth(grid.y)), vec2f(0.002));
  let pane = band(at.x, 0.05, 0.95, pw.x) * band(at.y, 0.14, 0.97, pw.y);
  let tint = mix(vec3f(0.020, 0.040, 0.060), vec3f(0.050, 0.075, 0.095), hash21(cell));
  (*s).albedo = mix(vec3f(0.34, 0.36, 0.37), tint, pane);
  (*s).roughness = mix(0.5, 0.06, pane);
  (*s).coat = pane;
  (*s).normal = normalize(n + (vec3f(hash21(cell + 1.0), hash21(cell + 2.0), hash21(cell + 3.0)) - 0.5) * 0.014 * pane);
  let sway = layered_noise(vec2f(uv.x * 9.0 + 3.0, uv.y * 2.0 - time * 0.30));
  let lick = layered_noise(vec2f(uv.x * 26.0 + sway * 2.0, uv.y * 7.0 - time * 0.85));
  let heat = clamp(1.25 - uv.y * 1.25 + (lick - 0.5) * 1.5, 0.0, 1.0);
  let fire = mix(vec3f(0.55, 0.012, 0.004), mix(vec3f(0.95, 0.16, 0.01), vec3f(1.0, 0.55, 0.07), smoothstep(0.62, 1.0, heat)), smoothstep(0.15, 0.62, heat));
  (*s).emission = fire * smoothstep(0.02, 0.45, heat) * pane * frame.lens.w * 0.16;
}

fn hall_wall(s: ptr<function, Surface>, bay: f32, level: f32, floors: f32, seed: f32, world: vec3f, n: vec3f, pw: vec2f) {
  let tones = array<vec3f, 6>(vec3f(0.60, 0.61, 0.61), vec3f(0.36, 0.37, 0.38), vec3f(0.56, 0.52, 0.44), vec3f(0.66, 0.66, 0.64), vec3f(0.20, 0.21, 0.23), vec3f(0.50, 0.42, 0.33));
  let along = normalize(cross(n, vec3f(0.0, 1.0, 0.0)));
  let x = bay * 3.3;
  let y = level * 3.1;
  let near = exp(-pw.x * 3.3 * 14.0);
  let rib = sin(x * 6.2832 / 0.30);
  let seam = 1.0 - smoothstep(0.012, 0.03 + pw.y * 3.1, abs(fract(y / 4.2) - 0.5) * 4.2 * step(0.1, fract(y / 4.2 + 0.5)));
  var wall = tones[u32(seed) % 6u] * mix(0.93, 1.05, hash21(floor(vec2f(x / 6.6, y / 4.2)) + seed));
  wall *= mix(1.0, 0.90 + 0.10 * rib, near) * (1.0 - seam * 0.35);
  wall = mix(wall, vec3f(0.19, 0.175, 0.15), stains(world, max(y, 0.0) + 0.05) * 0.35);
  (*s).albedo = wall;
  (*s).roughness = 0.48;
  (*s).metallic = 0.15;
  (*s).normal = normalize(n + along * cos(x * 6.2832 / 0.30) * 0.30 * near);
  if (level < -0.02 || level > floors - 0.05) { return; }
  let cell = vec2f(floor(bay / 4.0), floor(level));
  let at = vec2f(fract(bay / 4.0), fract(level));
  let wide = vec2f(pw.x / 4.0, pw.y);
  let use_of = hash21(vec2f(cell.x, seed + 5.0));
  let ground = 1.0 - step(0.5, cell.y);
  let glazed = ground * step(0.45, use_of) + step(0.5, cell.y) * step(0.74, hash21(vec2f(cell.y, seed + 9.0)));
  if (glazed > 0.5) {
    let opening = band(at.x, 0.02, 0.98, wide.x) * band(at.y, 0.06, 0.88, wide.y);
    var glass = plain_surface(n);
    window_glass(&glass, floor(vec2f(bay, level)), seed, vec2f(fract(bay), at.y), n);
    let mullion = 1.0 - smoothstep(0.015, 0.015 + pw.x * 1.5, abs(fract(bay + 0.5) - 0.5));
    (*s).albedo = mix((*s).albedo, mix(glass.albedo, vec3f(0.10), mullion), opening);
    (*s).roughness = mix((*s).roughness, mix(0.05, 0.5, mullion), opening);
    (*s).metallic *= 1.0 - opening;
    (*s).coat = opening * (1.0 - mullion);
    (*s).normal = normalize(mix((*s).normal, glass.normal, opening));
    (*s).emission = glass.emission * opening * (1.0 - mullion);
  } else if (ground > 0.5 && use_of < 0.22) {
    let door = band(at.x, 0.20, 0.62, wide.x) * band(at.y, 0.0, 0.93, wide.y);
    let slat = mix(0.75, 1.0, smoothstep(0.1, 0.4, abs(fract(level * 12.0) - 0.5) * 2.0));
    (*s).albedo = mix((*s).albedo, vec3f(0.42, 0.44, 0.46) * mix(1.0, slat, near), door);
    (*s).normal = normalize(mix((*s).normal, n, door));
  }
}

fn plinth(s: ptr<function, Surface>, bay: f32, level: f32, seed: f32, wall: vec3f, n: vec3f, slide: vec2f, pw: vec2f, detail: f32) {
  let course = level * 7.0;
  let row = floor(course);
  let brick = bay * 3.6 + fract(row * 0.5) * 1.0;
  let block = hash21(vec2f(floor(brick), row) + seed);
  let joint = min(min(fract(brick), 1.0 - fract(brick)) / 3.6 * 3.3, min(fract(course), 1.0 - fract(course)) / 7.0 * 3.1);
  let groove = (1.0 - smoothstep(0.012, 0.030 + pw.y * 2.0, joint)) * detail;
  let stone = mix(wall, vec3f(0.34, 0.31, 0.26), 0.55) * mix(0.80, 1.12, block);
  let span = fract(bay / 3.0) * 3.0;
  let pier = 1.0 - band(span, 0.32, 2.68, pw.x);
  let ledge = band(fract(level), 0.90, 1.0, pw.y);
  let deep = vec2f(span, fract(level)) - slide * 0.35 * detail;
  let arch = 0.40 + sqrt(max(1.0 - pow((deep.x - 1.5) / 0.86, 2.0), 0.0)) * 0.36;
  let niche = band(deep.x, 0.64, 2.36, pw.x) * band(deep.y, 0.05, arch, pw.y);
  let mouth = band(span, 0.64, 2.36, pw.x) * band(fract(level), 0.05, 0.40 + sqrt(max(1.0 - pow((span - 1.5) / 0.86, 2.0), 0.0)) * 0.36, pw.y);
  let use_of = hash21(vec2f(floor(bay / 3.0), floor(level)) + seed * 2.0);
  let fill = select(select(vec3f(0.030, 0.032, 0.034), shutter_tone(seed) * mix(0.55, 1.0, smoothstep(0.2, 0.8, fract(level * 26.0))), use_of > 0.45), stone * 0.62, use_of > 0.72);
  (*s).albedo = stone * mix(1.0, 0.55, groove) * mix(1.0, 1.16, max(pier, ledge));
  (*s).albedo = mix((*s).albedo, mix(stone * 0.40, fill, niche), mouth);
  let shadow = band(fract(level), 0.80, 0.90, 0.05) * (1.0 - ledge) + (1.0 - smoothstep(0.32, 0.46, span)) * step(0.32, span);
  (*s).occlusion = min((*s).occlusion, 1.0 - 0.45 * min(shadow, 1.0));
  let soot = smoothstep(0.42, 0.75, noise(vec2f(bay * 5.0, seed)) * 0.6 + noise(vec2f(bay * 1.7, level * 0.8)) * 0.4);
  (*s).albedo *= 1.0 - soot * 0.32;
  (*s).roughness = 0.90;
}

fn facade(s: ptr<function, Surface>, in: ObjectOut, n: vec3f) {
  let code = floor(in.uv.x / 64.0);
  let bay = in.uv.x - code * 64.0;
  let seed = floor(code / 4.0);
  let style = code - seed * 4.0;
  let floors = floor(in.uv.y / 128.0);
  let level = in.uv.y - floors * 128.0 - 8.0;
  let pw = max(vec2f(fwidth(in.uv.x), fwidth(in.uv.y)), vec2f(0.0015));
  let cell = vec2f(floor(bay), floor(level));
  let at = vec2f(fract(bay), fract(level));
  if (seed > 63.5) { hall_wall(s, bay, level, floors, seed, in.world, n, pw); return; }
  let v = normalize(frame.eye.xyz - in.world);
  let along = normalize(cross(n, vec3f(0.0, 1.0, 0.0)));
  let facing = max(dot(v, n), 0.12);
  let slide = vec2f(dot(v, along) / 3.3, v.y / 3.1) / facing;
  let detail = 1.0 - smoothstep(0.18, 0.55, max(pw.x, pw.y));
  let tone = plaster_tone(seed);
  let dirt = stains(in.world, max(level, 0.0) + 0.05);
  let rough_cast = untiled(vec2f(bay * 3.3, level * 3.1) * 0.35, 10, 0.12);
  let grain = clamp(grey(rough_cast.colour.rgb) / max(grey(mean_colour(10)), 1e-3), 0.6, 1.35);
  let pale = modern_tone(seed);
  var wall = mix(tone, pale, select(0.0, 1.0, style > 0.5)) * mix(1.0, grain, 0.7);
  if (style > 1.5 && style < 2.5) {
    let coating = array<vec3f, 5>(wall, vec3f(0.115, 0.135, 0.155), vec3f(0.175, 0.135, 0.095), vec3f(0.36, 0.38, 0.39), vec3f(0.060, 0.090, 0.110));
    wall = coating[u32(seed) % 5u] * mix(1.0, grain, 0.3);
  }
  let streak = smoothstep(0.52, 0.80, noise(vec2f(bay * 13.0, seed))) * (0.35 + 0.65 * noise(vec2f(bay * 3.0, level * 1.3)));
  wall *= 1.0 - streak * 0.30 * detail;
  wall = mix(wall, vec3f(0.19, 0.175, 0.15), dirt * 0.40);
  (*s).albedo = wall;
  (*s).roughness = 0.86;
  (*s).normal = perturb(n, along, rough_cast.normal, 0.35);
  let crown = step(11.5, floors) * exp(-max(floors - level, 0.0) * 0.45);
  let city_glow = (wall + 0.05) * frame.lens.w * (vec3f(0.019, 0.017, 0.016) + vec3f(1.0, 0.80, 0.58) * 0.040 * exp(-max(level, 0.0) * 0.22) + mix(vec3f(1.0, 0.82, 0.60), vec3f(0.55, 0.75, 1.0), step(0.6, hash21(vec2f(seed, 5.0)))) * 0.085 * crown);
  (*s).emission = city_glow;
  if (level < -0.02) { plinth(s, bay, level, seed, wall, n, slide, pw, detail); return; }
  if (level > floors - 0.06) { return; }
  if (style > 2.5) { terraced(s, cell, at, seed, wall, n, pw, slide, detail); return; }
  if (cell.y < 0.5 && style < 0.5) {
    let groove = abs(fract(at.y * 7.0) - 0.5) * 2.0;
    (*s).albedo *= mix(1.0, 0.55, smoothstep(0.86, 0.94, groove) * detail);
  }
  var low = vec2f(0.32, 0.03);
  var high = vec2f(0.68, 0.76);
  var recess = 0.24;
  if (style > 1.5) {
    low = vec2f(0.03, 0.10);
    high = vec2f(0.97, 0.95);
    recess = 0.10;
  } else if (style > 0.5) {
    low = vec2f(0.06, 0.02);
    high = vec2f(0.94, 0.80);
    recess = 0.35;
  }
  let shop = cell.y < 0.5 && style < 1.5;
  if (shop) {
    low = vec2f(0.10, 0.10);
    high = vec2f(0.90, 0.80);
    recess = 0.30;
  }
  if (cell.x < 0.5 && style < 1.5 && !shop) { low.x = max(low.x, 0.2); }
  let opening = band(at.x, low.x, high.x, pw.x * 0.6) * band(at.y, low.y, high.y, pw.y * 0.6);
  let deep = at - slide * recess * detail;
  let seen = band(deep.x, low.x, high.x, pw.x * 0.6) * band(deep.y, low.y, high.y, pw.y * 0.6);
  if (style < 0.5 && !shop) {
    let trim = band(at.x, low.x - 0.05, high.x + 0.05, pw.x) * band(at.y, low.y - 0.01, high.y + 0.07, pw.y) * (1.0 - opening);
    (*s).albedo = mix((*s).albedo, vec3f(0.62, 0.60, 0.55), trim * 0.8);
    let leaf = max(band(at.x, 0.09, 0.265, pw.x), band(at.x, 0.735, 0.91, pw.x)) * band(at.y, 0.03, 0.75, pw.y);
    let dye = shutter_tone(seed);
    let slat = mix(mix(0.55, 1.15, smoothstep(0.2, 0.8, fract(at.y * 42.0))), 0.9, smoothstep(0.004, 0.014, pw.y));
    let kept = step(0.06, hash21(cell + seed + 20.0));
    (*s).albedo = mix((*s).albedo, dye * slat, leaf * kept);
    (*s).roughness = mix((*s).roughness, 0.6, leaf * kept);
    let string_course = band(at.y, 0.965, 1.0, pw.y);
    (*s).albedo = mix((*s).albedo, vec3f(0.60, 0.58, 0.53), string_course * 0.6);
  }
  if (opening <= 0.0) { return; }
  let span = (deep - low) / (high - low);
  var panes = vec2f(2.0, select(3.0, 1.0, style > 0.5 || shop));
  if (style > 0.5) { panes.x = 3.0; }
  let grid = abs(fract(span * panes - 0.5) - 0.5) / panes * (high - low);
  let edge = min(deep - low, high - deep);
  let gap = min(min(grid.x * 3.3, grid.y * 3.1), min(edge.x * 3.3, edge.y * 3.1));
  let bars = (1.0 - smoothstep(0.035, 0.035 + max(pw.x, pw.y) * 3.0, gap)) * mix(0.35, 1.0, detail);
  let base_normal = (*s).normal;
  var glass = plain_surface(n);
  window_glass(&glass, cell, seed + style * 50.0, span, n);
  if (shop) {
    let own = hash21(cell + seed * 3.0);
    let middle = mix(0.24, 0.76, own);
    let poster = band(span.x, middle - 0.13, middle + 0.13, pw.x * 2.0) * band(span.y, 0.16, 0.66, pw.y * 2.0) * step(0.35, hash21(cell + seed + 2.0));
    let inside = mix(vec3f(0.075, 0.062, 0.050), vec3f(0.022, 0.021, 0.020), smoothstep(0.05, 0.75, span.y));
    glass.albedo = mix(inside, mix(vec3f(0.42, 0.40, 0.36), render_tone(own * 90.0) * 0.7, smoothstep(0.30, 0.36, span.y)), poster);
    glass.emission = vec3f(1.0, 0.82, 0.58) * mix(0.04, 0.55, step(0.25, hash21(vec2f(cell.x * 0.5, seed)))) * frame.lens.w * mix(0.5, 1.0, span.y);
  }
  let frame_tone = select(select(vec3f(0.58, 0.57, 0.54), vec3f(0.045, 0.047, 0.05), style > 0.5), vec3f(0.05, 0.045, 0.04), shop);
  glass.albedo = mix(glass.albedo, frame_tone, bars);
  glass.roughness = mix(glass.roughness, 0.5, bars);
  glass.coat *= 1.0 - bars;
  glass.emission *= 1.0 - bars;
  let reveal = opening * (1.0 - seen);
  let shade_top = mix(1.0, smoothstep(0.0, 0.30, high.y - deep.y) * 0.6 + 0.4, detail);
  (*s).albedo = mix((*s).albedo, glass.albedo, opening);
  (*s).albedo = mix((*s).albedo, wall * 0.42, reveal * detail);
  (*s).roughness = mix((*s).roughness, glass.roughness, seen * opening);
  (*s).coat = glass.coat * seen * opening * mix(0.7, 1.0, detail);
  (*s).normal = normalize(mix(base_normal, glass.normal, opening));
  (*s).emission = mix((*s).emission, glass.emission * seen, opening);
  (*s).occlusion = min((*s).occlusion, mix(1.0, shade_top, opening));
}

fn printed_shirt(at: vec2f, pick: f32, wide: vec2f) -> vec3f {
  let tone = (floor(pick / 16.0) + 0.5) / 16.0;
  let depth = (pick - floor(pick / 16.0) * 16.0 + 0.5) / 16.0;
  let base = shirt_colour(fract(tone * 7.31 + depth * 3.17), depth);
  let ink = select(vec3f(0.42, 0.41, 0.40), shirt_colour(fract(tone * 5.3 + depth * 9.1 + 0.4), 0.8), dot(base, vec3f(0.33)) > 0.11);
  if (at.y < 0.012) { return base; }
  let soft = clamp(wide, vec2f(0.012, 0.010), vec2f(0.5));
  let kind = u32(floor(hash21(vec2f(pick, 7.0)) * 8.0));
  let x = abs(at.x);
  var mark = 0.0;
  switch (kind) {
    case 0u: { mark = band(at.y, 0.52, 0.66, soft.y); }
    case 1u: {
      let letter = vec2f((at.x + 0.6) * 5.0, (at.y - 0.52) * 9.0);
      let cut = step(0.42, hash21(floor(letter * vec2f(3.0, 3.0)) + pick)) * step(0.16, fract(letter.x));
      mark = band(at.x, -0.6, 0.6, soft.x) * band(at.y, 0.52, 0.63, soft.y) * mix(0.55, cut, exp(-wide.x * 9.0));
    }
    case 2u: { mark = step(0.0, at.x); }
    case 3u: { mark = smoothstep(0.4 - soft.y * 9.0, 0.6 + soft.y * 9.0, abs(fract(at.y * 5.0) - 0.5) * 2.0); }
    case 4u: { mark = band(x, 0.60, 0.74, soft.x) + band(at.y, 0.86, 1.0, soft.y); }
    case 5u: { mark = 1.0 - smoothstep(0.38 - soft.x, 0.41 + soft.x, length((at - vec2f(0.0, 0.58)) * vec2f(1.0, 3.0))); }
    case 6u: { mark = band(at.y + at.x * 0.35, 0.50, 0.64, soft.y); }
    default: { mark = 0.0; }
  }
  return mix(base, ink, clamp(mark, 0.0, 1.0) * 0.92);
}

fn hull(s: ptr<function, Surface>, in: ObjectOut, n: vec3f) {
  let tone = in.uv.x;
  let kind = in.uv.y;
  let white = vec3f(0.70, 0.71, 0.715);
  if (kind > 50.0) {
    let plank = fract(in.uv.x / 0.09);
    let line = 1.0 - smoothstep(0.04, 0.10 + fwidth(in.uv.x) * 8.0, min(plank, 1.0 - plank));
    (*s).albedo = vec3f(0.33, 0.20, 0.105) * mix(0.8, 1.15, noise(in.uv * vec2f(11.0, 0.7))) * (1.0 - line * 0.55 * exp(-fwidth(in.uv.x) * 20.0));
    (*s).roughness = 0.7;
    return;
  }
  (*s).albedo = white;
  (*s).roughness = 0.16;
  (*s).coat = 0.9;
  let across = select(in.world.x, in.world.z, abs(n.x) > abs(n.z));
  (*s).albedo *= mix(0.92, 1.02, layered_noise(vec2f(across * 0.5, in.world.y * 0.18)));
  if (n.y > 0.8 && kind > 0.9 && kind < 1.5) { (*s).albedo *= vec3f(0.84, 0.83, 0.80); (*s).roughness = 0.62; (*s).coat = 0.0; }
  if (kind > 8.9) {
    let ripple = noise(in.world.xz * 6.0 + frame.options.z * 0.9);
    (*s).albedo = vec3f(0.035, 0.30, 0.36) * mix(0.8, 1.3, ripple);
    (*s).roughness = 0.05;
    return;
  }
  if (kind > 7.9) {
    var cloth = vec3f(0.62, 0.58, 0.50);
    if (tone > 0.85) { cloth = vec3f(0.020, 0.024, 0.034); }
    else if (tone > 0.6) { cloth = vec3f(0.30, 0.27, 0.23); }
    else if (tone > 0.5) { cloth = vec3f(0.60, 0.60, 0.59); }
    else if (tone > 0.34) { cloth = vec3f(0.025, 0.050, 0.115); }
    if (kind > 8.2) { cloth = select(vec3f(0.42, 0.016, 0.024), vec3f(0.62, 0.62, 0.60), tone > 0.5); }
    (*s).albedo = cloth * mix(0.85, 1.05, noise(in.world.xz * 9.0 + in.world.y * 7.0));
    (*s).roughness = 0.85;
    (*s).coat = 0.0;
    return;
  }
  if (kind > 2.5) {
    let width = fwidth(in.uv.x);
    let pane = floor(in.uv.x / 1.7);
    let gap = abs(fract(in.uv.x / 1.7) - 0.5) * 1.7;
    let post = smoothstep(0.80 - width, 0.82 + width * 0.5, gap) * exp(-width * 5.0);
    let luck = hash21(vec2f(pane, floor(in.world.y / 2.4)));
    let blind = step(0.80, luck) * smoothstep(0.02, 0.06, kind - 5.0) * 0.5;
    (*s).albedo = mix(mix(vec3f(0.010, 0.013, 0.017), vec3f(0.14, 0.135, 0.12), blind), vec3f(0.020), post);
    (*s).roughness = mix(0.03, 0.35, post);
    (*s).coat = 1.0 - post;
    (*s).emission = vec3f(1.0, 0.76, 0.48) * frame.lens.w * 0.55 * step(0.35, luck) * (1.0 - post);
    return;
  }
  if (kind < 0.9) {
    if (tone > 0.93) { (*s).albedo = vec3f(0.10, 0.115, 0.125); }
    else if (tone > 0.78) { (*s).albedo = vec3f(0.010, 0.019, 0.050); }
    else if (tone > 0.70) { (*s).albedo = vec3f(0.30, 0.285, 0.255); }
    let dance = noise(vec2f(across * 1.1 + frame.options.z * 0.5, in.world.y * 2.6 - frame.options.z * 0.35)) * noise(vec2f(across * 2.3 - frame.options.z * 0.4, in.world.y * 4.1));
    (*s).albedo *= 1.0 + smoothstep(0.24, 0.48, dance) * 0.35 * exp(-max(in.world.y, 0.0) * 0.9);
    let trim = smoothstep(0.405, 0.41, kind) * (1.0 - smoothstep(0.43, 0.435, kind));
    (*s).albedo = mix((*s).albedo, vec3f(0.42, 0.40, 0.37), trim * 0.7);
    let boot = 1.0 - smoothstep(0.14, 0.17, in.world.y);
    (*s).albedo = mix((*s).albedo, vec3f(0.018, 0.020, 0.026), boot);
  }
}

fn rooftop(s: ptr<function, Surface>, world: vec3f, code: vec2f) {
  let turn = clamp((code.y - 0.7) / 0.6, 0.0, 1.0) * 1.5707963;
  let across = vec2f(cos(turn), sin(turn));
  let at = vec2f(dot(world.xz, across), dot(world.xz, vec2f(-across.y, across.x)));
  let grain = max(length(fwidth(at)), 0.0005);
  let near = 1.0 - smoothstep(0.02, 0.10, grain);
  let pick = hash21(vec2f(floor(code.x), 5.0));
  let sheet = floor(at.x / 1.05);
  let worn = layered_noise(at * 0.19 + code.x);
  let lap = abs(fract(at.x / 1.05) - 0.5) * 1.05;
  let seam = 1.0 - smoothstep(0.022, 0.034 + grain, 0.525 - lap);
  let joint = 1.0 - smoothstep(0.020, 0.032 + grain, abs(fract(at.y / 9.0 + hash21(vec2f(sheet, code.x))) - 0.5) * 9.0);
  let pebble = mix(0.5, noise(at * 34.0) * 0.6 + noise(at * 71.0) * 0.4, near);
  let slabs = at / 0.62;
  let edge = 0.5 - max(abs(fract(slabs.x) - 0.5), abs(fract(slabs.y) - 0.5));
  let gap = 1.0 - smoothstep(0.012, 0.030 + grain * 1.6, edge);
  let felt = mix(vec3f(0.20, 0.20, 0.205), vec3f(0.34, 0.33, 0.32), step(0.5, fract(pick * 7.0))) * mix(0.86, 1.10, hash21(vec2f(sheet, code.x + 3.0))) * (1.0 - 0.45 * max(seam, joint * 0.8));
  let gravel = mix(vec3f(0.25, 0.24, 0.225), vec3f(0.36, 0.33, 0.285), fract(pick * 13.0)) * mix(0.62, 1.22, pebble);
  let tiles = mix(vec3f(0.42, 0.40, 0.37), vec3f(0.40, 0.25, 0.18), step(0.6, fract(pick * 17.0))) * mix(0.88, 1.08, hash21(floor(slabs) + code.x)) * (1.0 - 0.55 * gap);
  var tone = select(select(tiles, gravel, pick < 0.62), felt, pick < 0.34);
  let path = band(abs(fract(at.y / 23.0 + pick) - 0.5) * 23.0, -1.0, 0.75, 0.03 + grain);
  tone = mix(tone, vec3f(0.40, 0.39, 0.37) * mix(0.9, 1.06, hash21(floor(slabs) + 9.0)) * (1.0 - 0.5 * gap), path * step(pick, 0.62));
  let pond = smoothstep(0.56, 0.74, worn);
  let rim = band(worn, 0.545, 0.575, 0.012);
  tone = mix(tone, tone * vec3f(0.56, 0.57, 0.56), pond * 0.75);
  tone = mix(tone, tone * 1.20, rim * 0.5);
  tone = mix(tone, vec3f(0.075, 0.095, 0.045), smoothstep(0.62, 0.82, noise(at * 0.9 + 17.0)) * pond * 0.5);
  (*s).albedo = tone;
  (*s).roughness = mix(0.92, 0.70, pond);
}

fn object_surface(in: ObjectOut, front: bool) -> Shaded {
  let face = select(-1.0, 1.0, front);
  let n = normalize(in.normal) * face;
  let p = in.local;
  let ln = normalize(in.local_normal) * face;
  var s = plain_surface(n);
  var alpha = 1.0;
  s.occlusion = 1.0 - 0.84 * select(in.cover.y, in.cover.x, front);
  let hidden = (in.cover.z * 255.0 - 128.0) / 2000.0;
  let hidden_width = max(fwidth(hidden) * 0.7, 0.0002);
  let concealed = smoothstep(-hidden_width, hidden_width, hidden) * step(0.002, in.cover.z);
  s.local_reflection = step(f32(in.material), 31.0);
  lacquer = n;
  sticker = 0.0;
  let pixel = max(length(fwidth(p)), 0.0001);
  switch (in.material) {
    case 0u: {
      livery(&s, p, ln, in.cover.z > 0.002);
      if (concealed > 0.5) { carbon(&s, p, ln, 0.6); }
      lacquered(&s, p, ln, in.world, pixel);
      soiled(&s, p, ln, 1.0);
    }
    case 1u: {
      carbon(&s, p, ln, 0.75);
      if (concealed > 0.5) { s.albedo = vec3f(0.024, 0.024, 0.026); s.coat = 0.0; s.roughness = 0.82; }
      soiled(&s, p, ln, 0.8);
    }
    case 2u: {
      let across = abs(in.uv.y - 0.5) * 2.0;
      let spin = object.params.x;
      let wall = smoothstep(0.47, 0.60, across);
      let radius = length(p.yz);
      let round = atan2(p.z, p.y) / (2.0 * PI) + 0.5;
      let shoulder = smoothstep(0.20, 0.40, across);
      let texel = max(length(fwidth(p)), 1e-5);
      let age = clamp(object.flex.y * 0.85 + select(select(0.0, 0.10, object.params.z < 1.5), 0.20, object.params.z < 0.5), 0.0, 1.1);
      let wear = tyre_wear(round, p.x, shoulder, spin, texel, age);
      let right = tyre_wear(round, p.x + 0.0006, shoulder, spin, texel, age);
      let ahead = tyre_wear(round + 0.0006 / 2.23, p.x, shoulder, spin, texel, age);
      let around = normalize(cross(vec3f(1.0, 0.0, 0.0), ln));
      let slope = vec2f(right.x - wear.x, ahead.x - wear.x) / 0.0006 * (1.0 - wall);
      let bent = normalize(ln - vec3f(1.0, 0.0, 0.0) * slope.x + around * slope.y);
      s.normal = normalize((object.model * vec4f(bent, 0.0)).xyz);
      let unworn = band(across, mix(0.375, 0.440, age), 0.50, 0.012);
      let rubber = mix(vec3f(0.0150, 0.0147, 0.0145), vec3f(0.0300, 0.0286, 0.0268), wear.y);
      s.albedo = mix(mix(rubber, vec3f(0.013), unworn * 0.75), vec3f(0.018), wall);
      s.roughness = mix(mix(mix(0.98, 0.74, wear.z), 0.60, unworn * 0.8), 0.60, wall);
      s.metallic = 0.70 * (1.0 - wall);
      s.occlusion *= mix(1.0, 0.72 + 0.28 * smoothstep(-0.0009, 0.0003, wear.x), 1.0 - wall);
      if (object.params.z > 2.5) {
        let cut = tread(round, p.x, object.params.z > 3.5, texel, spin) * (1.0 - wall);
        s.albedo *= 1.0 - cut * 0.80;
        s.occlusion *= 1.0 - cut * 0.75;
      }
      if (frame.weather.x > 0.02) {
        let soaked = clamp(frame.weather.x * 3.0, 0.0, 1.0);
        s.albedo *= 1.0 - soaked * 0.45 * (1.0 - wall);
        s.roughness = mix(s.roughness, 0.34, soaked * 0.8);
      }
      let pw = max(fwidth(radius), 0.0003);
      let text = coat_strip(p, vec4f(900.0, 848.0, 2048.0, 128.0), 0.2493, 0.3522, spin, pw).r * wall * step(0.2493, radius) * mix(1.0, 0.45, step(0.5, spin));
      var compound = select(select(vec3f(0.72, 0.72, 0.70), vec3f(0.80, 0.52, 0.010), object.params.z < 1.5), vec3f(0.66, 0.018, 0.014), object.params.z < 0.5);
      if (object.params.z > 2.5) { compound = select(vec3f(0.020, 0.40, 0.055), vec3f(0.016, 0.13, 0.62), object.params.z > 3.5); }
      s.albedo = mix(s.albedo, compound, text * 0.92);
      let clung = clamp(object.soil.y * mix(0.25, 1.1, noise(vec2f(round * 90.0, p.x * 26.0))) * mix(0.75, 1.0, wall) + object.soil.x * wall * 0.22, 0.0, 0.8);
      s.albedo = mix(s.albedo, vec3f(0.140, 0.108, 0.070), clung);
      s.metallic *= 1.0 - clung;
      s.roughness = mix(s.roughness, 0.95, clung);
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
      let cover = paint_slot(11u);
      let radius = length(p.yz);
      let angle = atan2(p.y, p.z);
      s.albedo = cover.rgb;
      let fold = abs(fract(angle / 6.28318 * 12.0) - 0.5);
      s.albedo *= mix(1.0, 0.8, (1.0 - smoothstep(0.0, 0.03, fold)) * band(radius, 0.09, 0.15, 0.004) * (1.0 - object.params.x));
      s.roughness = 0.42;
      s.coat = 0.35;
      alpha = cover.w;
    }
    case 21u: { plate(&s, p, ln, select(vec2f(0.0), vec2f(-2502.0, 277.0), p.z < 0.0)); lacquered(&s, p, ln, in.world, pixel); soiled(&s, p, ln, 1.0); }
    case 22u: { plate(&s, p, ln, vec2f(-1870.0, 317.0)); lacquered(&s, p, ln, in.world, pixel); soiled(&s, p, ln, 1.0); }
    case 23u: {
      s.albedo = paint_slot(3u).rgb;
      s.roughness = 0.38;
      s.coat = 0.9;
    }
    case 24u: {
      let radius = length(p.yz);
      let pw = max(length(fwidth(p)), 0.0003);
      let ring = coat_strip(p, vec4f(900.0, 752.0, 2048.0, 80.0), 0.1552, 0.2477, object.params.x, pw);
      s.albedo = mix(vec3f(0.012, 0.0122, 0.013), ring.rgb, ring.a);
      s.metallic = 0.3 * (1.0 - ring.a);
      s.roughness = mix(0.30, 0.38, ring.a);
      s.coat = 0.6;
      let powder = clamp(object.soil.x * mix(0.35, 1.25, noise(vec2f(atan2(p.y, p.z) * 7.0, radius * 40.0))) * mix(1.0, 0.45, smoothstep(0.10, 0.24, radius)), 0.0, 0.85);
      s.albedo = mix(s.albedo, vec3f(0.040, 0.034, 0.029), powder * 0.75);
      s.roughness = mix(s.roughness, 0.85, powder);
      s.coat *= 1.0 - powder * 0.8;
    }
    case 25u: {
      s.albedo = paint_slot(5u).rgb;
      s.metallic = 0.9;
      s.roughness = 0.28;
    }
    case 16u: {
      let pw = max(length(fwidth(p)), 0.0001);
      let grain = noise(planar(p, ln) * 900.0) + noise(planar(p, ln) * 1900.0) * 0.5;
      let near = 1.0 - smoothstep(0.0004, 0.0014, pw);
      s.albedo = vec3f(0.017, 0.0175, 0.019);
      s.roughness = 0.62;
      let line = stitches(p.y - 0.640 - 0.075 * smoothstep(-0.46, -0.14, p.z), p.z, pw);
      s.albedo = mix(s.albedo, paint_slot(4u).rgb * 0.8, line);
      s.normal = bump(n, in.world, grain * 0.00010 * near);
    }
    case 18u: {
      let ink = legend_at(p, dpdx(p), dpdy(p));
      s.albedo = mix(unpack_colour(in.uv.x) * 0.9, ink.rgb, ink.a * step(0.5, ln.z));
      s.roughness = 0.38;
      s.coat = 0.35;
    }
    case 19u: { s.albedo = vec3f(0.004, 0.005, 0.009); s.roughness = 0.05; s.coat = 1.0; }
    case 4u: { lid(&s, p, ln, in.world, pixel, concealed); }
    case 5u: { s.albedo = vec3f(0.020); s.roughness = 0.82; }
    case 6u: { overall(&s, p, ln, in.world, pixel); s.albedo = mix(vec3f(grey(s.albedo)), s.albedo, mix(1.0, 0.80, after_dark())) * mix(0.62, 0.17, after_dark()); s.occlusion *= 0.80; }
    case 7u: { s.albedo = vec3f(0.006, 0.006, 0.009); s.roughness = 0.08; s.coat = 1.0; }
    case 8u: {
      let cell = length(fract(p.xy * 90.0) - 0.5);
      let bulb = 1.0 - smoothstep(0.14, 0.40, cell);
      s.albedo = mix(vec3f(0.095, 0.004, 0.004), vec3f(0.36, 0.035, 0.030), bulb);
      s.normal = bump(n, in.world, bulb * 0.0006 * (1.0 - smoothstep(0.0006, 0.0030, length(fwidth(p)))));
      s.roughness = 0.16;
      s.coat = 1.0;
      s.emission = vec3f(26.0, 0.5, 0.22) * object.params.z * (1.0 - smoothstep(0.18, 0.5, cell));
    }
    case 9u: {
      let radius = length(p.yz);
      let turn = atan2(p.y, p.z);
      let near = 1.0 - smoothstep(0.0008, 0.0030, max(length(fwidth(p)), 0.0001));
      let groove = noise(vec2f(radius * 900.0, 3.0)) * 0.6 + noise(vec2f(radius * 300.0, 9.0)) * 0.4;
      s.albedo = vec3f(0.032) * mix(1.0, mix(0.6, 1.5, groove), near);
      s.roughness = mix(0.50, mix(0.38, 0.68, groove), near);
      let row = fract(p.x * 125.0) - 0.5;
      let hole = fract(turn * 38.0 + floor(p.x * 125.0) * 0.5) - 0.5;
      let drilled = (1.0 - smoothstep(0.24, 0.34, length(vec2f(row, hole)))) * step(0.5, abs(ln.y) + abs(ln.z)) * step(0.120, radius) * near;
      s.albedo *= 1.0 - drilled * 0.9;
      let warm = object.params.y * smoothstep(0.072, 0.158, radius) * mix(0.82, 1.06, noise(vec2f(turn * 5.0, radius * 40.0))) * mix(1.0, 0.86, groove * near);
      s.emission = glow(warm) * mix(1.0, 1.35, drilled);
    }
    case 10u: {
      let brushed = noise(vec2f(dot(p, vec3f(31.0, 57.0, 23.0)), dot(p, vec3f(900.0, 760.0, -840.0))));
      let grime = layered_noise(vec2f(p.x * 60.0 + p.y * 41.0, p.z * 55.0 - p.y * 37.0));
      s.albedo = vec3f(0.46, 0.43, 0.40) * mix(0.72, 1.08, grime);
      s.metallic = 1.0;
      s.roughness = clamp(0.22 + 0.16 * grime + 0.10 * brushed * (1.0 - smoothstep(0.0008, 0.0025, pixel)), 0.1, 0.9);
      let hot = smoothstep(1.50, 2.0, p.z) * step(0.42, p.y) * step(p.y, 0.60) * step(abs(p.x), 0.10);
      let burn = clamp(hot + (noise(p.zy * vec2f(9.0, 30.0)) - 0.5) * 0.22 * step(0.01, hot), 0.0, 1.0);
      s.albedo = mix(s.albedo, vec3f(0.44, 0.29, 0.13), smoothstep(0.05, 0.40, burn));
      s.albedo = mix(s.albedo, vec3f(0.27, 0.13, 0.19), smoothstep(0.45, 0.70, burn));
      s.albedo = mix(s.albedo, vec3f(0.13, 0.17, 0.30), smoothstep(0.72, 0.90, burn));
      s.albedo = mix(s.albedo, vec3f(0.050, 0.046, 0.043), smoothstep(1.955, 1.982, p.z) * hot * 0.8);
      s.roughness = mix(0.28, 0.42, burn);
    }
    case 11u: {
      s.albedo = vec3f(0.86);
      s.metallic = 1.0;
      s.roughness = 0.05;
      if (object.params.x > 0.5 && ln.z > 0.5) {
        let uv = vec2f((p.x - 0.585 * sign(p.x)) / 0.196 + 0.5, 0.5 - (p.y - 0.722) / 0.060);
        let inset = vec2f(0.5 / f32(textureDimensions(mirrors).x), 0.0);
        let at = vec2f((clamp(uv.x, 0.0, 1.0) + select(0.0, 1.0, p.x > 0.0)) * 0.5, uv.y);
        let half_cell = select(vec2f(0.0, 0.5), vec2f(0.5, 1.0), p.x > 0.0);
        let shown = textureSampleLevel(mirrors, clamped, vec2f(clamp(at.x, half_cell.x + inset.x, half_cell.y - inset.x), at.y), 0.0).rgb;
        s.albedo = vec3f(0.0);
        s.metallic = 0.0;
        s.roughness = 1.0;
        let steam = clamp(frame.weather.x * 0.6, 0.0, 0.34) * (0.75 + 0.5 * noise(uv * vec2f(7.0, 3.0) + frame.options.z * 0.9));
        s.emission = mix(shown, sky_irradiance(vec3f(0.0, 1.0, 0.0)) / PI * 0.34, steam) * vec3f(0.84, 0.87, 0.88);
      }
    }
    case 12u: {
      s.albedo = paint_slot(4u).rgb;
      if (p.y > 0.9) { s.albedo = select(vec3f(0.012), vec3f(0.62, 0.72, 0.02), paint_slot(2u).y > 0.5); }
      s.roughness = 0.4;
      s.coat = 1.0;
    }
    case 13u: {
      let uv = in.uv;
      let shown = textureSampleGrad(panel, clamped, uv, dpdx(uv) * 0.6, dpdy(uv) * 0.6).rgb;
      let edge = smoothstep(0.0, 0.012, min(min(uv.x, 1.0 - uv.x) * 1.73, min(uv.y, 1.0 - uv.y)));
      s.albedo = vec3f(0.004);
      s.roughness = 0.12;
      s.coat = 0.7;
      s.emission = (shown + vec3f(0.0015, 0.0018, 0.0024)) * 1.5 * edge * object.params.y;
    }
    case 26u: {
      carbon(&s, p, ln, 0.55);
      let ink = legend_at(p, dpdx(p), dpdy(p));
      let cover = ink.a * smoothstep(0.80, 0.92, ln.z);
      s.albedo = mix(s.albedo, ink.rgb * 0.85, cover);
      s.roughness = mix(s.roughness, 0.5, cover);
      s.coat *= 1.0 - cover * 0.6;
    }
    case 27u: {
      let pw = max(length(fwidth(p)), 0.0001);
      let near = 1.0 - smoothstep(0.0004, 0.0013, pw);
      let q = vec2f(atan2(p.z, abs(p.x) - 0.120) * 0.016, p.y) / 0.0030;
      let row = floor(q.y);
      let cell = vec2f(fract(q.x + 0.5 * (row - 2.0 * floor(row * 0.5))) - 0.5, fract(q.y) - 0.5);
      let stud = smoothstep(0.42, 0.24, length(cell));
      s.albedo = vec3f(0.020, 0.0205, 0.022) * mix(1.0, mix(0.75, 1.2, stud), near);
      s.roughness = 0.70;
      s.normal = bump(n, in.world, stud * 0.00028 * near);
    }
    case 28u: {
      let pw = max(length(fwidth(p)), 0.0001);
      let near = 1.0 - smoothstep(0.0003, 0.0011, pw);
      let knit = woven(p, ln, 0.0013);
      let suede = noise(planar(p, ln) * 1500.0);
      let trim = paint_slot(4u).rgb;
      let suit = paint_slot(6u).rgb;
      let crease = creases(p * 1.7);
      let worn = layered_noise(planar(p, ln) * 46.0);
      let base = vec3f(0.024, 0.026, 0.031) * mix(1.0, mix(0.70, 1.30, suede), near) * mix(0.75, 1.45, worn);
      s.albedo = mix(base, trim * mix(0.86, 1.06, 0.5 + 0.5 * knit * near), concealed); 
      s.albedo *= mix(0.86, 0.34, after_dark()) * mix(0.62, 1.06, crease);
      s.roughness = mix(0.86, 0.60, concealed);
      let away = -hidden;
      let thread = max(stitches(away - 0.0016, p.y * 0.8 + p.z * 0.6, pw), stitches(away + 0.0016, p.y * 0.8 + p.z * 0.6, pw));
      s.albedo = mix(s.albedo, vec3f(0.42), thread * 0.75);
      let raised = smoothstep(-0.0007, 0.0004, hidden) * 0.00055;
      s.normal = bump(n, in.world, raised + (knit * 0.00005 * concealed + suede * 0.00010 * (1.0 - concealed)) * near + crease * 0.0028);
    }
    case 29u: {
      let index = u32(in.uv.x + 0.5);
      let colour = select(select(vec3f(0.10, 0.16, 1.0), vec3f(1.0, 0.030, 0.012), index < 10u), vec3f(0.03, 1.0, 0.09), index < 5u);
      let share = object.params.x * 15.0 - f32(index);
      let flash = select(1.0, step(0.5, fract(frame.options.z * 11.0)), object.params.x >= 1.0);
      let lit = clamp(share, 0.0, 1.0) * flash;
      s.albedo = mix(vec3f(0.10), colour, 0.35) * 0.35;
      s.roughness = 0.22;
      s.coat = 0.8;
      s.emission = colour * lit * mix(1.1, 2.4, smoothstep(0.2, 1.0, ln.z));
    }
    case 30u: {
      let pointer = step(in.uv.x, -0.5);
      s.albedo = mix(unpack_colour(in.uv.x) * 0.85, vec3f(0.80), pointer);
      let rim = smoothstep(0.35, 0.75, ln.z);
      s.albedo = mix(s.albedo * mix(0.10, 1.0, pointer), s.albedo, rim);
      s.roughness = 0.45;
      s.coat = 0.25;
    }
    case 31u: {
      let pw = max(length(fwidth(p)), 0.0001);
      let near = 1.0 - smoothstep(0.0004, 0.0014, pw);
      let cloth = woven(p, ln, 0.0008);
      s.albedo = mix(paint_slot(6u).rgb * 0.85, paint_slot(4u).rgb, concealed) * mix(0.90, 0.34, after_dark());
      s.albedo *= mix(1.0, mix(0.88, 1.06, 0.5 + 0.5 * cloth), near);
      let crease = creases(p);
      s.albedo *= mix(0.55, 1.06, crease) * mix(0.90, 1.05, layered_noise(planar(p, ln) * 14.0));
      let seam_line = stitches(abs(hidden) - 0.0022, p.z, pw);
      s.albedo = mix(s.albedo, s.albedo * 0.45 + 0.02, seam_line);
      s.roughness = 0.90;
      let fold = crease * 0.0065;
      s.normal = bump(n, in.world, cloth * 0.00002 * near + fold);
    }
    case 32u: {
      let pour = floor(in.uv.x / 4.0 + 0.5);
      let concrete = untiled(in.uv * 0.33 + hash22(vec2f(pour, 2.0)), 14, 0.2);
      let formwork = untiled(in.uv * 0.21, 3, 0.2);
      let grain = grey(concrete.colour.rgb) / max(grey(mean_colour(14)), 1e-3) * mix(1.0, grey(formwork.colour.rgb) / max(grey(mean_colour(3)), 1e-3), 0.6);
      s.albedo = vec3f(0.335, 0.325, 0.300) * clamp(grain, 0.4, 1.5) * mix(0.80, 1.12, hash21(vec2f(pour, 7.0)));
      s.albedo = mix(s.albedo, vec3f(0.070, 0.066, 0.055), stains(in.world, in.uv.y) * 0.62);
      s.albedo = mix(s.albedo, vec3f(0.045, 0.060, 0.026), (1.0 - smoothstep(0.02, 0.24, in.uv.y)) * smoothstep(0.4, 0.7, noise(in.uv * vec2f(1.1, 5.0))) * 0.6);
      let gap = abs(fract(in.uv.x / 4.0) * 4.0 - 2.0);
      s.albedo *= 1.0 - 0.75 * (1.0 - smoothstep(0.012, 0.022 + fwidth(in.uv.x), gap));
      let lift = length(vec2f(abs(gap - 1.2), in.uv.y - 0.95));
      s.albedo *= mix(0.35, 1.0, smoothstep(0.026, 0.034 + fwidth(in.uv.x), lift));
      let hit = scrapes(in.uv, 0.18, 0.80);
      s.albedo = mix(s.albedo, vec3f(0.018), hit.x * 0.85);
      s.albedo = mix(s.albedo, vec3f(0.52, 0.51, 0.48), hit.y * 0.8);
      s.normal = perturb(n, select(vec3f(1.0, 0.0, 0.0), vec3f(0.0, 0.0, 1.0), abs(n.x) > 0.7), concrete.normal, 0.8);
      s.roughness = mix(0.88, 0.55, hit.x * 0.7);
    }
    case 33u: {
      let beam = floor(in.uv.x / 4.0);
      let spangle = noise(in.uv * 26.0) * 0.5 + noise(in.uv * 7.0) * 0.5;
      let age = hash21(vec2f(beam, floor(in.world.y * 3.0)));
      s.albedo = vec3f(0.42, 0.43, 0.435) * mix(0.72, 1.05, spangle) * mix(0.62, 1.05, age) * mix(1.0, 0.50, stains(in.world, 0.6));
      s.metallic = mix(0.85, 0.55, age * age);
      s.roughness = mix(0.38, 0.66, spangle * 0.6 + age * 0.4);
      let bolt = length(vec2f(fract(in.uv.x / 2.0) * 2.0 - 1.0, fract(in.uv.y / 0.36) * 0.36 - 0.18));
      let rust = (1.0 - smoothstep(0.015, 0.11, bolt + noise(in.uv * 21.0) * 0.05)) * smoothstep(0.45, 0.8, age);
      s.albedo = mix(s.albedo, vec3f(0.20, 0.075, 0.025), rust * 0.7);
      s.metallic *= 1.0 - rust;
      s.albedo *= mix(0.45, 1.0, smoothstep(0.012, 0.02, bolt));
      let overlap = abs(fract(in.uv.x / 4.0 + 0.5) - 0.5) * 4.0;
      s.albedo *= mix(0.40, 1.0, smoothstep(0.004, 0.012 + fwidth(in.uv.x), overlap));
      let hit = scrapes(vec2f(in.uv.x, in.world.y * 0.5), -9.0, 9.0);
      s.albedo = mix(s.albedo, vec3f(0.022), hit.x * 0.75);
      s.metallic *= 1.0 - hit.x * 0.8;
      let dent = (noise(in.uv * vec2f(1.3, 0.5) + 4.0) - 0.5) * 0.22 * smoothstep(0.35, 0.7, noise(vec2f(in.uv.x * 0.08, 2.0)));
      s.normal = normalize(n + vec3f(0.0, dent, 0.0) + frame.forward.xyz * dent * 0.4);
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
      let kind = floor(in.uv.y + 0.0005);
      let uv = vec2f(in.uv.x, 1.0 - clamp(in.uv.y - kind, 0.0, 1.0));
      let pw = max(fwidth(in.uv.x) * 13.3, 0.004);
      let height = clamp(in.uv.y - kind, 0.0, 1.0);
      let age = noise(in.world.xz * 0.045 + kind * 3.0);
      s.albedo = sign_art(kind, uv, pw);
      let washed = grey(s.albedo) * vec3f(1.02, 1.0, 0.94) + 0.05;
      s.albedo = mix(s.albedo, washed, 0.06 + 0.26 * smoothstep(0.45, 0.85, age));
      s.albedo = mix(s.albedo, vec3f(0.105, 0.090, 0.066), stains(in.world, height * 0.95) * 0.42);
      let seam = abs(fract(in.uv.x * 4.0) - 0.5) * 3.0;
      s.albedo *= mix(1.0, 0.55, smoothstep(1.5 - 0.012 - pw * 0.3, 1.5, seam));
      let rivet = length(vec2f(1.5 - seam - 0.06, min(abs(height - 0.12), abs(height - 0.88)) * 0.9));
      s.albedo *= mix(0.5, 1.0, smoothstep(0.010, 0.014 + pw, rivet));
      let hit = scrapes(vec2f(in.uv.x * 12.0 + kind * 12.0, height), 0.15, 0.75);
      s.albedo = mix(s.albedo, vec3f(0.018), hit.x * 0.75);
      s.albedo = mix(s.albedo, vec3f(0.60), hit.y * 0.7);
      let bend = (noise(vec2f(in.uv.x * 26.0 + kind * 7.0, height * 1.5)) - 0.5) * 0.05;
      s.normal = normalize(n + vec3f(bend, bend * 0.6, -bend));
      s.roughness = mix(0.36, 0.7, stains(in.world, height));
    }
    case 37u: {
      let seam = min(abs(fract(in.uv.x / 1.2) * 1.2 - 0.6), abs(fract(in.uv.y / 2.4) * 2.4 - 1.2));
      let sheet = hash21(floor(in.uv / vec2f(1.2, 2.4) + 0.5) + floor(in.world.xz * 0.12));
      s.albedo = vec3f(0.50, 0.512, 0.522) * mix(0.88, 1.06, sheet);
      s.albedo = mix(s.albedo, vec3f(0.16, 0.145, 0.120), stains(in.world, max(in.world.y * 0.5, 0.2)) * 0.45);
      s.albedo *= mix(0.45, 1.0, smoothstep(0.006, 0.012 + fwidth(in.uv.x), seam));
      s.normal = normalize(n + (vec3f(hash21(vec2f(sheet, 1.0)), hash21(vec2f(sheet, 2.0)), hash21(vec2f(sheet, 3.0))) - 0.5) * 0.035);
      s.roughness = mix(0.34, 0.52, sheet);
    }
    case 38u: {
      s.albedo = vec3f(0.02, 0.028, 0.032);
      s.roughness = 0.04;
      s.coat = 1.0;
      alpha = 0.62;
      if (in.uv.x > 90.0) {
        let look = hash21(vec2f(floor(in.uv.x / 16.0), 3.0));
        let drop = select(3.5, mix(0.6, 2.9, fract(look * 17.3)), look < 0.45);
        let blind = smoothstep(drop - 0.01, drop + 0.01, in.uv.y);
        s.albedo = mix(mix(vec3f(0.016, 0.022, 0.026), vec3f(0.020, 0.034, 0.036), look), vec3f(0.42, 0.42, 0.41) * mix(0.85, 1.0, smoothstep(0.3, 0.6, abs(fract(in.uv.y * 14.0) - 0.5) * 2.0)), blind);
        alpha = max(mix(0.80, 0.50, min(frame.lens.w, 1.0)), blind * 0.97);
      }
    }
    case 39u: {
      let row = floor(in.world.y * 0.6);
      s.albedo = mix(vec3f(0.018, 0.050, 0.19), vec3f(0.55, 0.045, 0.02), step(0.72, hash21(vec2f(floor((in.world.x + in.world.z) * 0.09), row))));
      s.roughness = 0.45;
      let u = abs(fract(in.uv.x) - 0.5);
      let edge = smoothstep(0.36, 0.45, u);
      let corner = length(max(vec2f(u - 0.36, in.uv.y - 0.80) / vec2f(0.09, 0.20), vec2f(0.0)));
      if (u > 0.45 || corner > 1.0) { return Shaded(s, 0.0); }
      s.occlusion = mix(0.62, 1.0, smoothstep(0.0, 0.45, abs(in.uv.y))) * mix(1.0, 0.85, edge);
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
    case 43u: {
      let place = floor(in.uv * 0.5);
      let p = (in.uv - place * 2.0) * 2.0 - 1.0;
      let r = length(p);
      let grain = length(fwidth(in.uv)) * 2.0;
      let q = p * 5.6 / vec2f(1.0, 1.7320508);
      let near = min(length((q - round(q)) * vec2f(1.0, 1.7320508)), length((q + 0.5 - round(q + 0.5)) * vec2f(1.0, 1.7320508)));
      let dots = mix(smoothstep(0.46, 0.18, near), 0.34, smoothstep(0.06, 0.20, grain));
      let lens = 1.0 - smoothstep(0.94 - grain, 0.94 + grain, r);
      let tint = select(select(vec3f(0.002, 0.018, 0.006), vec3f(0.028, 0.012, 0.002), place.y < 2.5), vec3f(0.028, 0.002, 0.002), place.y < 1.5);
      let lit = step(place.x + 0.5, frame.options.w) * step(place.y, 1.5);
      s.albedo = mix(vec3f(0.012), tint * mix(0.35, 1.3, dots), lens);
      s.roughness = mix(0.6, 0.18, lens);
      s.coat = 0.8 * lens;
      s.emission = vec3f(9.0, 0.10, 0.04) * lens * lit * mix(0.35, 2.4, dots);
    }
    case 44u: { s.albedo = vec3f(0.24, 0.25, 0.27); s.roughness = 0.7; s.emission = vec3f(0.07, 0.073, 0.08) * mix(0.35, 1.5, hash21(floor(in.world.xz * 0.16))) * (1.0 + frame.lens.w * 1.6) * mix(0.35, 1.0, smoothstep(0.0, 3.0, in.uv.y)) * mix(0.7, 1.0, noise(in.uv * 1.3)); }
    case 45u: {
      let cell = floor(in.uv * vec2f(2.2, 5.0));
      s.albedo = vec3f(0.01);
      s.roughness = 0.2;
      s.emission = mix(vec3f(0.05, 0.4, 1.1), vec3f(0.9, 0.8, 0.5), hash21(cell)) * step(0.3, hash21(cell + 9.0)) * 0.9;
      if (indoors(in.world) || in.uv.x >= 8.0) {
        s.emission = select(0.8, 5.0, indoors(in.world)) * monitor(vec2f(in.uv.x - floor(in.uv.x / 8.0) * 8.0, in.uv.y), u32(in.uv.x / 8.0) % 4u, hash21(floor(in.world.xz * 0.4)));
      }
    }
    case 46u: { s.albedo = vec3f(0.66, 0.67, 0.68) * mix(1.0, 0.86, noise(in.uv * 2.0)); s.roughness = 0.42; }
    case 47u: { s.albedo = vec3f(0.55, 0.028, 0.014); s.roughness = 0.40; }
    case 48u: { s.albedo = vec3f(0.022, 0.023, 0.025); s.roughness = 0.55; }
    case 49u: {
      let row = 16.0 + floor(in.uv.y);
      let uv = vec2f(in.uv.x, 1.0 - fract(in.uv.y));
      let small = step(1.0, in.uv.y);
      let text = decal(uv, row_cell(row, 0.0, 2048.0));
      s.albedo = mix(mix(vec3f(0.008, 0.016, 0.055), vec3f(0.66), small), mix(vec3f(0.78), vec3f(0.012), small), text);
      s.albedo = mix(s.albedo, vec3f(0.11, 0.10, 0.08), stains(in.world, 0.7) * 0.35);
      s.roughness = 0.4;
    }
    case 50u: { s.albedo = vec3f(0.5); s.emission = vec3f(0.95, 0.97, 1.0) * mix(step(0.78, hash21(floor(in.world.xz * 0.18))), 1.0, min(frame.lens.w, 1.0)) * (1.0 + frame.lens.w * 0.35) * step(0.72, fract(in.uv.x * 0.7)) * step(0.3, fract(in.uv.y * 0.45)); }
    case 51u: {
      let team = select(floor(in.uv.y + 0.0005), frame.viewport.w, in.uv.y > 89.5);
      let tones = team_tones(u32(team));
      s.albedo = tones.back * mix(1.0, 0.75, stains(in.world, 0.8) * 0.5);
      s.roughness = 0.34;
    }
    case 52u: {
      let compound = i32(in.uv.x / 10.0 + 0.05);
      s.albedo = vec3f(0.016);
      s.roughness = 0.82;
      if (in.uv.y >= 0.0) {
        let ring = abs(fract(in.uv.y / 0.36) - 0.5) * 2.0;
        s.albedo *= mix(0.25, 1.0, 1.0 - smoothstep(0.86, 1.0, ring));
        s.normal = normalize(n + vec3f(0.0, (fract(in.uv.y / 0.36) - 0.5) * 1.1 * smoothstep(0.5, 1.0, ring), 0.0));
      } else {
        let r = fract(in.uv.x / 10.0 + 0.001) * 10.0;
        let paint_colour = select(select(vec3f(0.62), vec3f(0.62, 0.42, 0.01), compound == 1), vec3f(0.55, 0.012, 0.010), compound == 0);
        s.albedo = mix(s.albedo, paint_colour, band(r, 0.74, 0.80, max(fwidth(r), 0.004)));
        s.albedo = mix(s.albedo, vec3f(0.10, 0.10, 0.11), 1.0 - smoothstep(0.58, 0.60 + fwidth(r), r));
      }
    }
    case 53u: {
      let scuffed = layered_noise(in.world.xz * vec2f(1.3, 4.7)) * 0.6 + noise(in.world.xz * 23.0) * 0.4;
      s.albedo = vec3f(0.150, 0.155, 0.163) * mix(0.93, 1.05, scuffed);
      s.roughness = 0.13 + 0.10 * scuffed;
      if (!indoors(in.world)) {
        let across = vec4f(dpdx(in.world.xz), dpdy(in.world.xz));
        let spread = across.x * across.w - across.y * across.z;
        let back = reflect(normalize(in.world - frame.eye.xyz), vec3f(0.0, 1.0, 0.0));
        if (back.y > 0.03 && abs(spread) > 1e-12) {
          let away = back.xz * (3.03 / back.y);
          let share = vec2f(away.x * across.w - away.y * across.z, away.y * across.x - away.x * across.y) / spread;
          let hit = in.uv + dpdx(in.uv) * share.x + dpdy(in.uv) * share.y - vec2f(3.55, 2.68);
          let blur = 0.05 + 0.10 * scuffed + 0.02 * length(away);
          var tube = band(abs(hit.y), 1.23, 1.55, blur) * (1.0 - smoothstep(3.05 - blur, 3.05 + blur, abs(hit.x)));
          for (var k = 0; k < 4; k++) {
            let bar = array<f32, 4>(-2.93, -0.90, 1.12, 2.93)[k];
            tube += band(hit.x - bar, -0.05, 0.05, blur) * (1.0 - smoothstep(1.1 - blur, 1.1 + blur, abs(hit.y))) * 0.10 / (0.10 + blur);
          }
          let glance = 0.04 + 0.60 * pow(1.0 - clamp(back.y, 0.0, 1.0), 5.0);
          s.emission = vec3f(4.6, 4.3, 3.9) * clamp(tube, 0.0, 1.0) * glance * 0.55;
        }
      }
      if (indoors(in.world)) {
        let tile = abs(fract(in.world.xz / 3.0) - 0.5);
        let joint = smoothstep(0.4985 - fwidth(in.world.x) * 0.3, 0.4995, max(tile.x, tile.y));
        s.albedo = vec3f(0.085, 0.088, 0.093) * mix(0.96, 1.04, noise(in.world.xz * 3.0)) * (1.0 - 0.5 * joint);
        s.roughness = 0.17 + 0.05 * noise(in.world.xz * 1.3);
        var open = 0.0;
        for (var k = 0; k < 9; k++) {
          let turn = f32(k) * 2.399963;
          let lean = sqrt(f32(k) / 9.0) * 1.9;
          open += car_shade(in.world, in.world + vec3f(cos(turn) * lean, 1.0, sin(turn) * lean));
        }
        s.occlusion = mix(0.10, 1.0, open / 9.0);
      }
    }
    case 54u: {
      let ground = untiled(in.world.xz * 0.5, 4, 0.2);
      s.albedo = ground.colour.rgb * 0.55 * mix(0.75, 1.15, layered_noise(in.world.xz * 0.15));
      s.normal = perturb(n, vec3f(1.0, 0.0, 0.0), ground.normal, 0.8);
      s.roughness = 0.88;
    }
    case 55u: {
      let kind = floor(frame.options.z / 6.0 + in.world.x * 0.001) % 16.0;
      let zoom = vec2f(in.uv.x, (0.5 - in.uv.y) * 7.2 + 0.5);
      let pw = fwidth(in.uv.x);
      var shown = sign_tones(u32(kind)).back * mix(0.6, 1.2, in.uv.y);
      if (abs(zoom.y - 0.5) < 0.5) { shown = mix(shown, sign_tones(u32(kind)).ink, decal(zoom, row_cell(kind, 0.0, 2048.0))); }
      let dots = fract(in.uv * vec2f(320.0, 180.0)) - 0.5;
      let lamps = mix(smoothstep(0.5, 0.2, length(dots)) * 1.9, 1.0, smoothstep(0.001, 0.003, pw));
      s.albedo = vec3f(0.006);
      s.roughness = 0.35;
      s.emission = shown * lamps * 1.5;
    }
    case 56u: {
      s.albedo = mix(vec3f(0.36, 0.21, 0.145), vec3f(0.10, 0.052, 0.032), step(0.7, hash21(floor(in.world.xz * 1.5))));
      s.roughness = 0.8;
    }
    case 57u: {
      let cell = fract(in.uv * vec2f(8.0, 4.0)) - 0.5;
      let far = smoothstep(0.02, 0.10, fwidth(in.uv.x));
      let bead = mix(smoothstep(0.42, 0.22, length(cell)) * 2.6, 1.0, far);
      s.albedo = mix(vec3f(0.05), vec3f(0.42, 0.42, 0.38), bead * 0.3);
      s.roughness = 0.15;
      s.emission = vec3f(1.0, 0.97, 0.91) * bead * frame.lens.w * 34.0;
    }
    case 58u: { facade(&s, in, n); if (frame.runoff.w > 0.5) { neon(&s, in.uv); } }
    case 59u: {
      let kind = in.uv.y;
      let dirt = stains(in.world, 0.9);
      if (kind > 10.5 && kind < 11.5) {
        let petal = array<vec3f, 4>(vec3f(0.36, 0.03, 0.12), vec3f(0.55, 0.50, 0.46), vec3f(0.42, 0.03, 0.02), vec3f(0.48, 0.30, 0.05))[u32(hash21(floor(in.world.xz * 0.4)) * 3.99)];
        let spot = noise(in.world.xz * 27.0 + in.world.y * 23.0);
        s.albedo = mix(vec3f(0.028, 0.050, 0.016), petal, smoothstep(0.50, 0.62, spot)) * mix(0.6, 1.1, noise(in.world.zy * 40.0));
        s.normal = normalize(n + (vec3f(spot, noise(in.world.zy * 21.0), noise(in.world.yx * 25.0)) - 0.5) * 1.3);
        s.translucency = 0.2;
      } else if (kind > 12.5) {
        let rib = abs(fract((in.world.x + in.world.z) / 0.7) - 0.5) * 2.0;
        s.albedo = mix(vec3f(0.115, 0.235, 0.195), vec3f(0.20, 0.33, 0.28), layered_noise(in.world.xz * 0.6 + in.world.y)) * mix(0.72, 1.0, smoothstep(0.0, 0.14, 1.0 - rib)) * mix(1.0, 0.7, dirt * 0.6);
      } else if (kind > 11.5) {
        s.albedo = vec3f(0.010, 0.012, 0.013);
        s.coat = 1.0;
      } else if (kind > 8.5 && kind < 9.5) {
        s.albedo = vec3f(0.62, 0.60, 0.55);
        s.emission = vec3f(3.4, 2.7, 1.8) * frame.lens.w;
      } else if (kind > 7.5 && kind < 8.5) {
        let paint = array<vec3f, 12>(vec3f(0.62, 0.63, 0.64), vec3f(0.016, 0.017, 0.019), vec3f(0.17, 0.175, 0.18), vec3f(0.34, 0.35, 0.36), vec3f(0.030, 0.055, 0.14), vec3f(0.30, 0.022, 0.018), vec3f(0.05, 0.085, 0.06), vec3f(0.44, 0.40, 0.31), vec3f(0.012, 0.30, 0.32), vec3f(0.62, 0.17, 0.012), vec3f(0.70, 0.71, 0.72), vec3f(0.014, 0.10, 0.42));
        s.albedo = paint[u32(in.uv.x) % 12u];
        s.coat = 1.0;
      } else if (kind > 6.5) {
        let leaf = noise(in.world.xz * 23.0 + in.world.y * 17.0);
        s.albedo = mix(vec3f(0.018, 0.034, 0.012), vec3f(0.075, 0.105, 0.034), leaf);
        s.normal = normalize(n + (vec3f(leaf, noise(in.world.zy * 21.0), noise(in.world.yx * 25.0)) - 0.5) * 1.3);
        s.translucency = 0.2;
      } else if (kind > 4.5) {
        window_glass(&s, floor(in.world.xz), floor(in.uv.x), vec2f(0.5), n);
      } else if (kind > 3.5) {
        let slat = fract(in.world.y * 14.0);
        let fine = exp(-fwidth(in.world.y) * 40.0);
        s.albedo = shutter_tone(floor(in.uv.x)) * mix(1.0, mix(0.45, 1.15, smoothstep(0.1, 0.7, slat)), fine) * mix(1.0, 0.72, dirt * 0.5);
        s.normal = normalize(n + vec3f(0.0, 0.45 * fine * step(abs(n.y), 0.5), 0.0));
      } else if (kind > 2.5) {
        let seam = abs(fract(select(in.world.x, in.world.z, abs(n.x) > abs(n.z)) / 0.62) - 0.5) * 2.0;
        s.albedo = mix(vec3f(0.115, 0.125, 0.135), vec3f(0.19, 0.20, 0.205), layered_noise(in.world.xz * 0.7 + in.world.y)) * mix(0.55, 1.0, smoothstep(0.0, 0.10 + fwidth(in.world.x) * 3.0, 1.0 - seam));
      } else if (kind > 1.5) { s.albedo = mix(vec3f(0.58, 0.565, 0.53), vec3f(0.30, 0.285, 0.25), dirt * 0.65); }
      else if (kind > 0.5) {
        s.albedo = mix(vec3f(0.30, 0.285, 0.26), vec3f(0.17, 0.165, 0.16), layered_noise(in.world.xz * 0.5));
      } else { s.albedo = mix(plaster_tone(floor(in.uv.x)), vec3f(0.20, 0.185, 0.16), dirt * 0.45); }
      s.roughness = select(0.85, 0.50, kind > 2.5 && kind < 4.8);
      if (kind > 4.5 && kind < 6.0) { s.roughness = 0.05; }
      if (kind > 7.5 && kind < 8.5) { s.roughness = 0.35; }
      if (kind > 11.5 && kind < 12.5) { s.roughness = 0.05; }
      if (kind > 0.5 && kind < 1.5 && n.y > 0.9) { rooftop(&s, in.world, in.uv); }
    }
    case 60u: {
      let tile = untiled(in.uv * 0.42, 12, 0.10);
      s.albedo = mix(tile.colour.rgb, vec3f(grey(tile.colour.rgb)), 0.42) * mix(0.55, 0.95, layered_noise(in.world.xz * 0.4));
      s.normal = perturb(n, vec3f(1.0, 0.0, 0.0), tile.normal, 1.0);
      s.roughness = 0.80;
    }
    case 61u: {
      let shade_index = floor(in.uv.x / 8.0 + 0.001);
      let along = in.uv.x - shade_index * 8.0;
      let stripe = step(0.5, fract(along / 0.36));
      let dye = array<vec3f, 4>(vec3f(0.03, 0.11, 0.07), vec3f(0.33, 0.03, 0.025), vec3f(0.03, 0.07, 0.20), vec3f(0.38, 0.24, 0.07))[u32(shade_index) % 4u];
      s.albedo = mix(select(dye, vec3f(0.070, 0.045, 0.030), is_limestone() && shade_index < 15.5), select(vec3f(0.60, 0.58, 0.52), select(dye, vec3f(0.085, 0.056, 0.038), is_limestone()), shade_index > 3.5 || is_limestone()), mix(stripe, 0.5, smoothstep(0.1, 0.4, fwidth(along))));
      if (shade_index > 15.5) { s.albedo = cloth(u32(shade_index) - 16u, vec2f((along - 0.6) / 3.84, in.uv.y)); }
      s.roughness = 0.9;
      s.translucency = 0.35;
    }
    case 62u: {
      if (in.uv.y > 5.0) {
        let up_trunk = in.uv.y - 10.0;
        let turn = in.uv.x * 9.0;
        let climb = up_trunk * 6.5 + sin(in.uv.x * 12.566) * 0.22 + noise(vec2f(in.uv.x * 14.0, up_trunk * 2.0)) * 0.7;
        let scar = vec2f(turn + climb, turn - climb);
        let ridge = abs(fract(climb) - 0.35);
        let fibre = noise(vec2f(in.uv.x * 90.0, up_trunk * 5.0));
        let deep = (smoothstep(0.22, 0.02, ridge) * 0.75 + fibre * 0.35) * exp(-fwidth(climb) * 1.5);
        let worn = layered_noise(vec2f(in.uv.x * 6.0, up_trunk * 0.9));
        s.albedo = mix(vec3f(0.120, 0.098, 0.074), vec3f(0.185, 0.160, 0.128), worn) * mix(1.0, 0.42, clamp(deep, 0.0, 1.0)) * mix(0.85, 1.12, noise(scar * 0.8));
        s.normal = bump(n, in.world, (0.5 - deep) * 0.012 * exp(-fwidth(climb) * 2.0));
        s.roughness = 0.95;
      } else {
        let leaflet = abs(fract(in.uv.x * 21.0 - in.uv.y * 1.6) - 0.5) * 2.0;
        let soft = clamp(fwidth(in.uv.x * 21.0), 0.02, 1.0);
        alpha = mix(1.0 - smoothstep(0.68 - soft * 0.3, 0.72 + soft * 0.3, leaflet), 0.55, smoothstep(0.35, 0.9, soft));
        alpha *= 1.0 - smoothstep(1.8, 4.0, fwidth(in.uv.x) * 3.5 / max(fwidth(in.uv.y) * 0.42, 1e-6));
        alpha = max(alpha, 1.0 - smoothstep(0.03, 0.06, in.uv.y));
        if (alpha < 0.25) { alpha = 0.0; }
        s.albedo = mix(vec3f(0.040, 0.075, 0.020), vec3f(0.115, 0.125, 0.040), hash21(floor(in.world.xz * 3.0)) * 0.6 + in.uv.x * 0.3);
        s.roughness = 0.82;
        s.translucency = 0.35;
      }
    }
    case 63u: { hull(&s, in, n); }
    case 64u: {
      if (in.uv.y > 19.0) {
        s.albedo = vec3f(0.42, 0.405, 0.375) * mix(0.75, 1.08, layered_noise(in.uv * vec2f(1.1, 3.0)));
        s.albedo *= mix(0.55, 1.0, smoothstep(0.006, 0.014 + fwidth(in.uv.x), abs(fract(in.uv.x / 1.6) - 0.5) * 1.6));
        s.roughness = 0.78;
      } else {
        let stone = untiled(in.uv * 0.45, 13, 0.12);
        let wet = 1.0 - smoothstep(0.25, 0.75, in.world.y + (noise(in.uv * vec2f(1.3, 0.2)) - 0.5) * 0.5);
        s.albedo = vec3f(0.33, 0.305, 0.26) * clamp(grey(stone.colour.rgb) / max(grey(mean_colour(13)), 1e-3), 0.4, 1.5);
        s.albedo = mix(s.albedo, vec3f(0.028, 0.040, 0.022), wet * 0.85);
        s.normal = perturb(n, select(vec3f(0.0, 1.0, 0.0), vec3f(1.0, 0.0, 0.0), abs(n.y) > 0.7), stone.normal, 0.9);
        s.roughness = mix(0.85, 0.30, wet);
        if (n.y > 0.7) {
          let plank = fract(in.uv.x / 0.14);
          let gap = (1.0 - smoothstep(0.03, 0.08 + fwidth(in.uv.x) * 8.0, min(plank, 1.0 - plank))) * exp(-fwidth(in.uv.x) * 14.0);
          s.albedo = vec3f(0.245, 0.215, 0.178) * mix(0.72, 1.15, hash21(vec2f(floor(in.uv.x / 0.14), 3.0))) * mix(0.85, 1.1, noise(in.uv * vec2f(9.0, 1.2))) * (1.0 - gap * 0.7);
          s.normal = n;
          s.roughness = 0.82;
        }
      }
    }
    case 65u: {
      let pour = untiled(in.uv * 0.3, 9, 0.12);
      let grain = clamp(grey(pour.colour.rgb) / max(grey(mean_colour(9)), 1e-3), 0.5, 1.4);
      s.albedo = mix(vec3f(0.30, 0.295, 0.28), vec3f(0.11, 0.105, 0.10), stains(in.world, 0.8) * 0.5) * grain;
      if (in.uv.y < 6.5) {
        let paint = band(in.uv.y, 1.1, 3.1, 0.02);
        s.albedo = mix(s.albedo, vec3f(0.70, 0.695, 0.67) * mix(0.82, 1.05, grain - 0.4) * mix(0.62, 1.0, smoothstep(0.0, 0.5, in.uv.y - 1.1 + noise(in.uv * 2.0) * 0.4)), paint * 0.9);
        s.albedo = mix(s.albedo, vec3f(0.42, 0.025, 0.018), band(in.uv.y, 3.1, 3.35, 0.02) * 0.9);
      }
      let joint = abs(fract(in.uv.x / 6.0) - 0.5) * 6.0;
      s.albedo *= mix(0.45, 1.0, smoothstep(0.02, 0.05 + fwidth(in.uv.x), joint));
      s.roughness = 0.72;
    }
    case 66u: { s.albedo = vec3f(0.6); s.emission = (vec3f(4.6, 4.2, 3.6) * step(n.y, -0.5) + vec3f(0.8, 0.74, 0.62)) * frame.forward.w; }
    case 67u: {
      let solid = in.uv.y > 7.5;
      let slatted = in.uv.y > 5.5 && !solid;
      let glazed = in.uv.y > 3.5 && !slatted && !solid;
      let owner = floor((in.uv.y - 8.0) * 0.5);
      let y = select(in.uv.y - select(select(0.0, 6.0, slatted), 4.0, glazed), in.uv.y - 8.0 - owner * 2.0, solid);
      let pw = max(fwidth(in.uv.x), fwidth(in.uv.y));
      let hand = smoothstep(0.93 - pw, 0.93 + pw, y);
      if (solid) {
        let rain = noise(vec2f(in.uv.x * 7.0, owner)) * smoothstep(0.1, 0.9, y);
        s.albedo = mix(modern_tone(owner), vec3f(0.66, 0.65, 0.62), hand) * (1.0 - rain * 0.16);
        s.roughness = 0.85;
      } else if (slatted) {
        let slat = smoothstep(0.42 - pw * 6.0, 0.42 + pw * 6.0, abs(fract(y * 7.0) - 0.5) * 2.0);
        let post = 1.0 - smoothstep(0.02, 0.02 + pw * 1.5, abs(fract(in.uv.x / 1.6) - 0.5) * 1.6);
        alpha = max(mix(slat, 0.62, smoothstep(0.03, 0.10, pw)), max(hand, post));
        if (alpha < 0.2) { alpha = 0.0; }
        s.albedo = vec3f(0.64, 0.64, 0.62);
        s.roughness = 0.45;
      } else if (glazed) {
        alpha = max(0.46, hand);
        s.albedo = mix(vec3f(0.19, 0.25, 0.255), vec3f(0.55), hand);
        s.roughness = 0.08;
      } else {
        let bar = abs(fract(in.uv.x / 0.125) - 0.5) * 2.0;
        let ring = abs(length(vec2f(fract(in.uv.x / 0.25) - 0.5, (y - 0.78) / 0.25)) - 0.36);
        let thin = max(1.0 - smoothstep(0.18, 0.18 + pw * 16.0, bar), 1.0 - smoothstep(0.05, 0.05 + pw * 6.0, ring));
        alpha = max(mix(thin, 0.30, smoothstep(0.03, 0.09, pw)), max(hand, 1.0 - smoothstep(0.05, 0.05 + pw, y)));
        if (alpha < 0.2) { alpha = 0.0; }
        s.albedo = vec3f(0.018, 0.020, 0.021);
        s.roughness = 0.5;
      }
    }
    case 68u: {
      if (in.uv.x > 9.5) { festoon(&s, in.uv - vec2f(10.0, 0.0), n); } else if (in.uv.x > 1.5) { flame_wall(&s, vec2f(in.uv.x - 2.0, in.uv.y), in.world, n); } else { lit_globe(&s, in.uv, n); }
    }
    case 69u: { alpha = emblem(&s, in.uv, in.world); }
    case 70u: { neon_sign(&s, in.uv, n); }
    case 71u: {
      s.albedo = vec3f(0.130, 0.088, 0.054);
      s.roughness = 0.55;
      let bulb = step(0.93, hash21(floor(in.world.xz * 0.8) + floor(in.world.y * 0.8) * 7.31));
      s.emission = after_dark() * vec3f(1.0, 0.56, 0.19) * (0.42 + 0.30 * clamp(-n.y, 0.0, 1.0) + bulb * 2.4);
    }
    case 72u: {
      let at = planar(in.world, n);
      let near = 1.0 - smoothstep(0.0004, 0.0016, max(length(fwidth(in.world)), 0.00001));
      let grit = noise(at * 900.0) * 0.6 + noise(at * 2100.0) * 0.4;
      let oil = smoothstep(0.52, 0.80, noise(at * 9.0) * 0.6 + noise(at * 31.0) * 0.4);
      s.albedo = vec3f(0.50, 0.49, 0.465) * mix(1.0, mix(0.72, 1.12, grit), near) * mix(0.84, 1.04, noise(at * 26.0)) * mix(1.0, 0.42, oil);
      s.metallic = 0.92;
      s.roughness = mix(0.46, 0.30, oil);
      s.normal = bump(n, in.world, grit * 0.00022 * near);
    }
    case 73u: {
      let run = in.uv.y;
      let heat = clamp(0.95 - run * 1.35 + (noise(vec2f(run * 11.0, in.uv.x * 3.0)) - 0.5) * 0.55, 0.0, 1.0);
      let straw = mix(vec3f(0.55, 0.53, 0.50), vec3f(0.56, 0.44, 0.29), smoothstep(0.05, 0.35, heat));
      let violet = mix(straw, vec3f(0.37, 0.25, 0.26), smoothstep(0.38, 0.62, heat));
      let bead = 1.0 - smoothstep(0.0012, 0.0030 + fwidth(run), abs(fract(run / 0.105 + 0.5) - 0.5) * 0.105);
      s.albedo = mix(violet, vec3f(0.23, 0.27, 0.36), smoothstep(0.66, 0.92, heat)) * mix(1.0, 0.45, bead);
      s.metallic = 1.0;
      s.roughness = mix(0.27, 0.42, noise(planar(in.world, n) * 60.0));
    }
    case 74u: { carbon(&s, in.world, n, 0.7); }
    case 75u: {
      s.albedo = select(vec3f(0.60, 0.60, 0.61), vec3f(0.94, 0.60, 0.20), in.uv.x > 4.0) * mix(0.88, 1.0, noise(planar(in.world, n) * 40.0));
      s.metallic = 1.0;
      s.roughness = 0.24;
    }
    case 76u: {
      let at = planar(in.world, n);
      s.albedo = vec3f(0.062, 0.062, 0.065) * mix(0.75, 1.25, noise(at * 340.0)) * mix(0.85, 1.1, noise(at * 45.0));
      s.metallic = 0.35;
      s.roughness = 0.36;
    }
    default: { s.albedo = vec3f(1.0, 0.0, 1.0); }
  }
  s.coat_normal = lacquer;
  return Shaded(s, alpha);
}

fn object_lit(in: ObjectOut, front: bool) -> vec4f {
  let pillar = is_pillar(in.local);
  if (torn_off(in.local) || (pillar && object.flex.w > 0.75)) { discard; }
  let shaded = object_surface(in, front);
  if (shaded.alpha <= 0.0) { discard; }
  let colour = haze(shade(shaded.surface, in.world, in.clip.xy), in.world);
  let faded = dot(colour, vec3f(0.2126, 0.7152, 0.0722)) * vec3f(1.25, 1.55, 1.9);
  return vec4f(select(colour, mix(colour, faded, 0.85), object.soil.w > 0.5), select(1.0, 0.5, pillar || shaded.alpha < 0.95 || object.soil.w > 0.5));
}

@fragment fn object_fragment(in: ObjectOut, @builtin(front_facing) front: bool) -> @location(0) vec4f {
  return object_lit(in, front);
}

@fragment fn object_captured(in: ObjectOut, @builtin(front_facing) front: bool) -> @location(0) vec4f {
  let lit = object_lit(in, front);
  if (lit.a < 0.95 && (u32(in.clip.x) + u32(in.clip.y)) % 2u == 0u) { discard; }
  return lit;
}

@fragment fn object_blended(in: ObjectOut, @builtin(front_facing) front: bool) -> @location(0) vec4f {
  let shaded = object_surface(in, front);
  let v = normalize(frame.eye.xyz - in.world);
  let edge = pow(1.0 - min(abs(dot(v, normalize(in.normal))), 1.0), 5.0);
  let alpha = select(shaded.alpha, clamp(shaded.alpha + edge, 0.0, 1.0), in.material == 38u);
  if (alpha < 0.004) { discard; }
  let colour = haze(shade(shaded.surface, in.world, in.clip.xy), in.world);
  return vec4f(colour * alpha, alpha);
}
