struct Frame {
  view_proj: mat4x4f,
  previous_view_proj: mat4x4f,
  inverse_view_proj: mat4x4f,
  cascades: array<mat4x4f, 4>,
  cascade_ends: vec4f,
  cascade_texels: vec4f,
  eye: vec4f,
  sun_direction: vec4f,
  sun_colour: vec4f,
  irradiance: array<vec4f, 9>,
  viewport: vec4f,
  options: vec4f,
  blob: vec4f,
  forward: vec4f,
  marks: vec4f,
  lens: vec4f,
  shades: array<mat4x4f, 6>,
  cover: array<vec4f, 12>,
  hall: vec4f,
  runoff: vec4f,
  grid: vec4f,
  weather: vec4f,
  outline: array<vec4f, 32>,
  dots: array<vec4f, 24>,
  tarmac: array<vec4f, 2>,
  fans: vec4f,
}

struct Lamp {
  place: vec4f,
  aim: vec4f,
  colour: vec4f,
}

@group(0) @binding(0) var<uniform> frame: Frame;
@group(0) @binding(1) var shadow_maps: texture_depth_2d_array;
@group(0) @binding(2) var shadow_sampler: sampler_comparison;
@group(0) @binding(3) var tiled: sampler;
@group(0) @binding(4) var clamped: sampler;
@group(0) @binding(5) var sky_cube: texture_cube<f32>;
@group(0) @binding(6) var near_cube: texture_cube<f32>;
@group(0) @binding(7) var occlusion: texture_2d<f32>;
@group(0) @binding(8) var surface_colour: texture_2d_array<f32>;
@group(0) @binding(9) var surface_normal: texture_2d_array<f32>;
@group(0) @binding(10) var decals: texture_2d<f32>;
@group(0) @binding(11) var tree_colour: texture_2d<f32>;
@group(0) @binding(12) var tree_normal: texture_2d<f32>;

@group(0) @binding(13) var sky_map: texture_2d<f32>;
@group(0) @binding(15) var words: texture_2d<f32>;
@group(0) @binding(16) var<storage, read> paint: array<vec4f>;
@group(0) @binding(17) var coats: texture_2d_array<f32>;
@group(0) @binding(18) var grounds: texture_2d_array<f32>;
@group(0) @binding(19) var legend: texture_2d<f32>;
@group(0) @binding(20) var panel: texture_2d<f32>;
@group(0) @binding(21) var mirrors: texture_2d<f32>;
@group(0) @binding(22) var track_marks: texture_2d_array<f32>;
@group(0) @binding(23) var leaf_colour: texture_2d<f32>;
@group(0) @binding(24) var leaf_normal: texture_2d<f32>;

@group(0) @binding(25) var<storage, read> lamp_cells: array<u32>;
@group(0) @binding(26) var<storage, read> lamps: array<Lamp>;
@group(0) @binding(27) var emblems: texture_2d<f32>;

const LAMP_CELL: f32 = 12.0;
const LAMP_STRIDE: u32 = 8u;
const PI: f32 = 3.14159265;

struct Surface {
  albedo: vec3f,
  roughness: f32,
  normal: vec3f,
  metallic: f32,
  coat: f32,
  coat_normal: vec3f,
  occlusion: f32,
  emission: vec3f,
  local_reflection: f32,
  translucency: f32,
}

fn plain_surface(normal: vec3f) -> Surface {
  return Surface(vec3f(0.5), 0.6, normal, 0.0, 0.0, normal, 1.0, vec3f(0.0), 0.0, 0.0);
}

fn hash21(p: vec2f) -> f32 {
  var q = fract(vec3f(p.xyx) * 0.1031);
  q += dot(q, q.yzx + 33.33);
  return fract((q.x + q.y) * q.z);
}

fn hash22(p: vec2f) -> vec2f {
  var q = fract(vec3f(p.xyx) * vec3f(0.1031, 0.1030, 0.0973));
  q += dot(q, q.yzx + 33.33);
  return fract((q.xx + q.yz) * q.zy);
}

fn noise(p: vec2f) -> f32 {
  let i = floor(p);
  let f = fract(p);
  let u = f * f * (3.0 - 2.0 * f);
  let a = mix(hash21(i), hash21(i + vec2f(1.0, 0.0)), u.x);
  let b = mix(hash21(i + vec2f(0.0, 1.0)), hash21(i + vec2f(1.0, 1.0)), u.x);
  return mix(a, b, u.y);
}

fn layered_noise(p: vec2f) -> f32 {
  return noise(p) * 0.5 + noise(p * 2.13 + 17.0) * 0.27 + noise(p * 4.31 + 5.0) * 0.15 + noise(p * 9.1) * 0.08;
}

fn band(x: f32, low: f32, high: f32, softness: f32) -> f32 {
  let w = max(softness, 1e-5);
  return smoothstep(low - w, low + w, x) * (1.0 - smoothstep(high - w, high + w, x));
}

fn sky_irradiance(n: vec3f) -> vec3f {
  let c = frame.irradiance;
  var e = c[0].rgb + c[1].rgb * n.y + c[2].rgb * n.z + c[3].rgb * n.x;
  e += c[4].rgb * n.x * n.y + c[5].rgb * n.y * n.z + c[6].rgb * (3.0 * n.z * n.z - 1.0);
  e += c[7].rgb * n.x * n.z + c[8].rgb * (n.x * n.x - n.y * n.y);
  e = max(e, vec3f(0.0));
  return mix(e, vec3f(dot(e, vec3f(0.3333))), smoothstep(-0.4, -0.95, n.y) * 0.75);
}

fn sun_visibility(world: vec3f, normal: vec3f, pixel: vec2f) -> f32 {
  let depth = dot(world - frame.eye.xyz, frame.forward.xyz);
  var cascade = 3;
  for (var i = 1; i < 4; i++) {
    if (depth < frame.cascade_ends[i]) {
      cascade = i;
      break;
    }
  }
  let near_clip = (frame.cascades[0] * vec4f(world, 1.0)).xyz;
  if (all(abs(near_clip.xy) < vec2f(0.98)) && near_clip.z < 0.999) { cascade = 0; }
  let texel = frame.cascade_texels[cascade];
  let slope = 1.0 - clamp(dot(normal, frame.sun_direction.xyz), 0.0, 1.0);
  let offset = world + normal * texel * (1.2 + 2.2 * slope);
  let clip = frame.cascades[cascade] * vec4f(offset, 1.0);
  let uv = clip.xy * vec2f(0.5, -0.5) + 0.5;
  if (any(uv < vec2f(0.0)) || any(uv > vec2f(1.0)) || clip.z > 1.0) {
    return 1.0;
  }
  let angle = (hash21(floor(pixel)) + frame.blob.z * 0.618034) * 2.0 * PI;
  let turn = mat2x2f(cos(angle), sin(angle), -sin(angle), cos(angle));
  let size = f32(textureDimensions(shadow_maps).x);
  let radius = clamp(0.014 / texel, 1.1, 4.5) / size;
  let bias = texel * 1.2 / (frame.lens.z + texel * size);
  var total = 0.0;
  for (var i = 0; i < 12; i++) {
    let r = sqrt((f32(i) + 0.5) / 12.0);
    let a = f32(i) * 2.399963;
    let tap = turn * vec2f(cos(a), sin(a)) * r * radius;
    total += textureSampleCompareLevel(shadow_maps, shadow_sampler, uv + tap, cascade, clip.z - bias);
  }
  let fade = smoothstep(frame.cascade_ends.w * 0.85, frame.cascade_ends.w, depth);
  return mix(total / 12.0, 1.0, fade);
}

fn distribution(nh: f32, a: f32) -> f32 {
  let a2 = a * a;
  let d = nh * nh * (a2 - 1.0) + 1.0;
  return a2 / (PI * d * d);
}

fn visibility(nv: f32, nl: f32, a: f32) -> f32 {
  let a2 = a * a;
  let v = nl * sqrt(nv * nv * (1.0 - a2) + a2);
  let l = nv * sqrt(nl * nl * (1.0 - a2) + a2);
  return 0.5 / max(v + l, 1e-5);
}

fn under_lacquer(f0: vec3f, coat: f32) -> vec3f {
  let root = sqrt(f0);
  let sunk = (1.0 - 5.0 * root) / (5.0 - root);
  return mix(f0, sunk * sunk, coat);
}

fn grazing(f0: vec3f) -> f32 {
  return clamp(dot(f0, vec3f(16.5)), 0.0, 1.0);
}

fn fresnel(f0: vec3f, vh: f32) -> vec3f {
  return f0 + (grazing(f0) - f0) * pow(1.0 - min(vh, 1.0), 5.0);
}

fn environment_brdf(f0: vec3f, roughness: f32, nv: f32) -> vec3f {
  let c0 = vec4f(-1.0, -0.0275, -0.572, 0.022);
  let c1 = vec4f(1.0, 0.0425, 1.04, -0.04);
  let r = roughness * c0 + c1;
  let a004 = min(r.x * r.x, exp2(-9.28 * nv)) * r.x + r.y;
  let ab = vec2f(-1.04, 1.04) * a004 + r.zw;
  return f0 * ab.x + ab.y * grazing(f0);
}

fn reflected(direction: vec3f, roughness: f32, local: f32) -> vec3f {
  let level = roughness * 6.0;
  let sky = textureSampleLevel(sky_cube, clamped, direction, level).rgb;
  if (local <= 0.0) {
    return sky;
  }
  return mix(sky, textureSampleLevel(near_cube, clamped, direction, level).rgb, local);
}

fn lamp_cell(world: vec3f) -> u32 {
  if (frame.lens.w <= 0.0 && frame.cover[0].w <= 0.0 && !indoors(world)) { return 0u; }
  let origin = vec2f(bitcast<f32>(lamp_cells[0]), bitcast<f32>(lamp_cells[1]));
  let at = floor((world.xz - origin) / LAMP_CELL);
  let size = vec2f(f32(lamp_cells[2]), f32(lamp_cells[3]));
  if (any(at < vec2f(0.0)) || any(at >= size)) { return 0u; }
  return 4u + (u32(at.y) * lamp_cells[2] + u32(at.x)) * LAMP_STRIDE;
}

fn lamp_strength(lamp: Lamp, toward: vec3f, distance: f32) -> vec3f {
  let beam = smoothstep(mix(-0.05, 0.56, lamp.colour.w), mix(0.80, 0.985, lamp.colour.w), dot(-toward, lamp.aim.xyz));
  let near = distance / lamp.place.w;
  let window = max(1.0 - near * near * near * near, 0.0);
  let far = distance / 22.0;
  return lamp.colour.rgb * mix(frame.lens.w, frame.forward.w, lamp.aim.w) * beam * window * window / (1.0 + far * far);
}

fn box_shade(p: vec3f, ray: vec3f, centre: vec3f, half_size: vec3f) -> f32 {
  let inverse = 1.0 / (ray + select(vec3f(1e-4), vec3f(-1e-4), ray < vec3f(0.0)));
  let middle = (centre - p) * inverse;
  let extent = abs(inverse) * half_size;
  let enter = max(max(middle.x - extent.x, middle.y - extent.y), middle.z - extent.z);
  let leave = min(min(middle.x + extent.x, middle.y + extent.y), middle.z + extent.z);
  if (leave < 0.0) { return 1.0; }
  let soft = 0.10 + max(enter, 0.0) * 0.16;
  return smoothstep(-soft, soft, enter - leave);
}

fn wheel_shade(p: vec3f, ray: vec3f, centre: vec3f, half_size: vec3f) -> f32 {
  let q = (centre - p) / half_size;
  let r = ray / half_size;
  let along = max(dot(q, r) / dot(r, r), 0.0);
  let soft = 0.14 + along * 0.35;
  return smoothstep(1.0 - soft, 1.0 + soft, length(q - r * along));
}

fn car_shade(world: vec3f, lamp: vec3f) -> f32 {
  var clear = 1.0;
  for (var i = 0; i < i32(frame.blob.y); i++) {
    let p = (frame.shades[i] * vec4f(world, 1.0)).xyz;
    let ray = normalize((frame.shades[i] * vec4f(lamp, 1.0)).xyz - p);
    let middle = vec3f(0.0, 0.5, 0.0) - p;
    let along = max(dot(middle, ray), 0.0);
    if (distance(middle, ray * along) > 3.2) { continue; }
    var own = box_shade(p, ray, vec3f(0.0, 0.42, -0.2), vec3f(0.34, 0.26, 2.45));
    own = min(own, box_shade(p, ray, vec3f(0.0, 0.30, 0.35), vec3f(0.80, 0.22, 1.25)));
    own = min(own, box_shade(p, ray, vec3f(0.0, 0.16, -2.55), vec3f(0.92, 0.07, 0.24)));
    own = min(own, box_shade(p, ray, vec3f(0.0, 0.78, 2.35), vec3f(0.50, 0.10, 0.20)));
    for (var k = 0; k < 4; k++) {
      let side = f32(k & 1) * 2.0 - 1.0;
      let back = f32(k >> 1);
      own = min(own, wheel_shade(p, ray, vec3f(side * 0.80, 0.36, mix(-1.72, 1.68, back)), vec3f(mix(0.17, 0.22, back), 0.36, 0.36)));
    }
    clear *= own;
  }
  return mix(0.04, 1.0, clear);
}

fn off_box(p: vec2f, half_size: vec2f) -> f32 {
  let q = abs(p) - half_size;
  return length(max(q, vec2f(0.0))) + min(max(q.x, q.y), 0.0);
}

fn beneath_cars(world: vec3f) -> f32 {
  var open = 1.0;
  for (var i = 0; i < i32(frame.blob.y); i++) {
    let p = (frame.shades[i] * vec4f(world, 1.0)).xyz;
    if (dot(p, p) > 20.0 || p.y > 0.25) { continue; }
    let floor_shade = 1.0 - smoothstep(-0.35, 0.75, off_box(p.xz - vec2f(0.0, 0.1), vec2f(0.72, 1.75)));
    let nose = 1.0 - smoothstep(-0.15, 0.45, off_box(p.xz - vec2f(0.0, -2.45), vec2f(0.85, 0.30)));
    let tail = 1.0 - smoothstep(-0.20, 0.60, off_box(p.xz - vec2f(0.0, 2.30), vec2f(0.45, 0.25)));
    var own = (1.0 - 0.88 * floor_shade) * (1.0 - 0.35 * nose) * (1.0 - 0.45 * tail);
    for (var k = 0; k < 4; k++) {
      let side = f32(k & 1) * 2.0 - 1.0;
      let back = f32(k >> 1);
      let off = off_box(p.xz - vec2f(side * 0.80, mix(-1.72, 1.68, back)), vec2f(mix(0.14, 0.18, back), 0.06));
      own *= 1.0 - 0.90 * exp(-max(off, 0.0) * 5.5);
    }
    open = min(open, own);
  }
  return open;
}

fn after_dark() -> f32 {
  return smoothstep(0.6, 2.0, frame.lens.w);
}

fn lamp_light(s: Surface, world: vec3f, v: vec3f, f0: vec3f, diffuse_colour: vec3f, a: f32) -> vec3f {
  let cell = lamp_cell(world);
  if (cell == 0u) { return vec3f(0.0); }
  let nv = max(dot(s.normal, v), 0.02);
  let cnv = max(dot(s.coat_normal, v), 0.02);
  let wide = min(a + 0.045, 1.0);
  let glint = select(1.0, 0.22, indoors(world));
  var light = vec3f(0.0);
  for (var i = 0u; i < lamp_cells[cell]; i++) {
    let lamp = lamps[lamp_cells[cell + 1u + i]];
    let to = lamp.place.xyz - world;
    let distance = length(to);
    let l = to / distance;
    let nl = dot(s.normal, l);
    let cnl = dot(s.coat_normal, l);
    if (nl <= 0.0 && s.translucency <= 0.0) { continue; }
    var radiance = lamp_strength(lamp, l, distance);
    if (max(radiance.x, radiance.z) < 0.002) { continue; }
    if (s.local_reflection <= 0.0 && frame.blob.y > 0.0) { radiance *= car_shade(world, lamp.place.xyz); }
    let h = normalize(l + v);
    let vh = max(dot(v, h), 0.0);
    let f = fresnel(f0, vh);
    if (nl > 0.0) {
      let shine = f * distribution(max(dot(s.normal, h), 0.0), wide) * visibility(nv, nl, wide) * (1.0 - s.translucency * 0.6);
      light += (diffuse_colour * (1.0 - f) / PI + shine * glint) * radiance * nl;
    }
    light += diffuse_colour * vec3f(1.05, 1.08, 0.6) * radiance * s.translucency * s.occlusion * max(0.25 - 0.15 * nl, 0.0) / PI;
    if (s.coat > 0.0 && cnl > 0.0) {
      light += radiance * cnl * s.coat * (0.04 + 0.96 * pow(1.0 - min(vh, 1.0), 5.0)) * min(distribution(max(dot(s.coat_normal, h), 0.0), 0.05) * visibility(cnv, cnl, 0.05), 900.0);
    }
  }
  return light;
}

fn lamp_glow(world: vec3f) -> vec3f {
  let cell = lamp_cell(world);
  var light = vec3f(0.0);
  if (cell == 0u) { return light; }
  for (var i = 0u; i < lamp_cells[cell]; i++) {
    let lamp = lamps[lamp_cells[cell + 1u + i]];
    let to = lamp.place.xyz - world;
    let distance = length(to);
    light += lamp_strength(lamp, to / distance, distance);
  }
  return light;
}

fn sheltered(world: vec3f) -> f32 {
  if (frame.cover[0].w <= 0.0) { return 1.0; }
  var inside = 0.0;
  for (var i = 0; i < 11; i++) {
    let a = frame.cover[i].xyz;
    let along = frame.cover[i + 1].xyz - a;
    let t = clamp(dot(world.xz - a.xz, along.xz) / dot(along.xz, along.xz), 0.0, 1.0);
    let at = a + along * t;
    let aside = distance(world.xz, at.xz);
    if (aside < frame.cover[0].w && world.y < at.y + 5.75 && world.y > at.y - 2.0) {
      let along_all = (f32(i) + t) / 11.0 * frame.cover[1].w;
      let portal = min(along_all, frame.cover[1].w - along_all);
      inside = max(inside, 1.0 - exp(-max(portal, 0.0) / 11.0));
    }
  }
  return mix(1.0, 0.36, inside);
}

fn indoors(world: vec3f) -> bool {
  return world.y < -250.0;
}

const HALL_HALF: vec3f = vec3f(8.2, 2.35, 9.0);
const HALL_MIDDLE: vec3f = vec3f(2.8, 2.35, -1.0);
const HALL_SEEN: vec3f = vec3f(-2.8, -1.6, 0.8);

fn in_hall(world: vec3f, direction: vec3f) -> vec3f {
  let place = world - frame.hall.xyz - HALL_MIDDLE;
  let safe = direction + select(vec3f(1e-4), vec3f(-1e-4), direction < vec3f(0.0));
  let reach = (sign(safe) * HALL_HALF - place) / safe;
  return place + direction * max(min(reach.x, min(reach.y, reach.z)), 0.0) - HALL_SEEN;
}

fn shade(s: Surface, world: vec3f, pixel: vec2f) -> vec3f {
  return shade_from(s, world, world, pixel);
}

fn shade_from(s: Surface, world: vec3f, lit_from: vec3f, pixel: vec2f) -> vec3f {
  let v = normalize(frame.eye.xyz - world);
  let l = frame.sun_direction.xyz;
  let n = s.normal;
  let nv = max(dot(n, v), 0.02);
  let nl = dot(n, l);
  let variance = dpdx(n) * dpdx(n) + dpdy(n) * dpdy(n);
  let spread = min(dot(variance, vec3f(1.0)) * 0.5, 0.18);
  let roughness = clamp(sqrt(sqrt(pow(s.roughness, 4.0) + spread)), 0.045, 1.0);
  let a = roughness * roughness;
  let f0 = under_lacquer(mix(vec3f(0.04) * (1.0 - s.translucency * 0.7), s.albedo, s.metallic), s.coat);
  let diffuse_colour = s.albedo * (1.0 - s.metallic);
  let around = textureLoad(occlusion, clamp(vec2i(pixel * frame.options.y), vec2i(0), vec2i(textureDimensions(occlusion)) - 1), 0);
  var ao = min(s.occlusion, mix(1.0, around.a, frame.options.x)) * sheltered(world);
  if (s.local_reflection <= 0.0 && n.y > 0.7) { ao = min(ao, beneath_cars(world)); }

  var light = vec3f(0.0);
  var sun = 0.0;
  let room = indoors(world);
  let local = select(s.local_reflection, 1.0, room);
  if (!room && (nl > 0.0 || s.translucency > 0.0)) {
    sun = sun_visibility(lit_from, s.coat_normal, pixel);
  }
  let radiance = frame.sun_colour.rgb * sun;
  let h = normalize(l + v);
  let vh = max(dot(v, h), 0.0);
  var coat_loss = 1.0;
  if (nl > 0.0 && sun > 0.0) {
    let nh = max(dot(n, h), 0.0);
    let f = fresnel(f0, vh) * max(1.0 - s.translucency * 2.0, 0.08);
    let specular = f * distribution(nh, a) * visibility(nv, nl, a);
    let diffuse = diffuse_colour * (1.0 - f) / PI;
    light += (diffuse + specular) * radiance * nl;
  }
  if (s.translucency > 0.0) {
    let through = pow(max(dot(-v, l), 0.0), 3.0) * 0.8 + 0.30;
    let within = mix(0.35, 1.0, s.occlusion) * (0.7 + 0.3 * n.y);
    light += diffuse_colour * (frame.sun_colour.rgb * vec3f(0.050, 0.056, 0.030) + sky_irradiance(vec3f(0.0, 1.0, 0.0)) * vec3f(0.16, 0.19, 0.12)) * within * s.translucency;
    light += diffuse_colour * vec3f(0.98, 1.10, 0.58) * radiance * through * s.translucency * max(0.0, 0.62 - 0.45 * nl) * s.occlusion / PI;
  }
  let r = reflect(-v, n);
  let around_light = select(sky_irradiance(n), vec3f(1.0, 0.99, 0.97) * (0.26 + 0.16 * n.y), room);
  let bounce = diffuse_colour * around_light / PI;
  let horizon = clamp(1.0 + 1.4 * dot(r, s.coat_normal), 0.0, 1.0);
  let specular_ao = clamp(pow(nv + ao, exp2(-16.0 * roughness - 1.0)) - 1.0 + ao, 0.0, 1.0);
  let mirror = reflected(select(r, in_hall(world, r), room), roughness, local) * environment_brdf(f0, roughness, nv) * horizon * horizon * (1.0 - s.translucency * 0.8);
  light += bounce * ao + mirror * specular_ao + diffuse_colour * around.rgb;
  light += lamp_light(s, world, v, f0, diffuse_colour, a) * mix(ao, 1.0, 0.4);

  if (s.coat > 0.0) {
    let cn = s.coat_normal;
    let cnv = max(dot(cn, v), 0.02);
    let cv = dpdx(cn) * dpdx(cn) + dpdy(cn) * dpdy(cn);
    let coat_roughness = clamp(sqrt(sqrt(0.00003 + min(dot(cv, vec3f(1.0)) * 0.5, 0.1))), 0.06, 0.6);
    let cr = reflect(-v, cn);
    let coat_ao = clamp(pow(cnv + ao, 0.45) - 1.0 + ao, 0.0, 1.0);
    let cf = (0.04 + 0.96 * pow(1.0 - min(cnv, 1.0), 5.0)) * s.coat;
    var gloss = reflected(select(cr, in_hall(world, cr), room), coat_roughness, local) * cf * coat_ao;
    let cnl = dot(cn, l);
    if (cnl > 0.0 && sun > 0.0) {
      let ca = coat_roughness * coat_roughness;
      let cs = (0.04 + 0.96 * pow(1.0 - min(vh, 1.0), 5.0)) * s.coat;
      gloss += min(distribution(max(dot(cn, h), 0.0), ca) * visibility(cnv, cnl, ca), 900.0) * cs * radiance * cnl;
    }
    light = light * (1.0 - cf) + gloss;
  }
  return light + s.emission;
}

fn haze(colour: vec3f, world: vec3f) -> vec3f {
  let to = world - frame.eye.xyz;
  let distance = length(to);
  let direction = to / max(distance, 1e-3);
  let amount = 1.0 - exp(-(distance * 0.000165 + max(distance - 900.0, 0.0) * 0.00012) * frame.sun_colour.w);
  let flat_direction = normalize(vec3f(direction.x, max(direction.y, 0.03), direction.z));
  let air = textureSampleLevel(sky_cube, clamped, flat_direction, 4.5).rgb;
  let glow = pow(max(dot(direction, frame.sun_direction.xyz), 0.0), 8.0);
  return mix(colour, air * vec3f(0.93, 0.98, 1.05) + frame.sun_colour.rgb * 0.012 * glow, amount);
}

fn heading(v: vec3f, otherwise: vec3f) -> vec3f {
  let square = dot(v, v);
  return select(otherwise, v * inverseSqrt(max(square, 1e-12)), square > 1e-10);
}

fn across(normal: vec3f) -> vec3f {
  let least = select(vec3f(1.0, 0.0, 0.0), vec3f(0.0, 0.0, 1.0), abs(normal.x) > 0.7);
  return normalize(cross(normal, least));
}

fn perturb(normal: vec3f, tangent: vec3f, detail: vec3f, strength: f32) -> vec3f {
  let t = heading(tangent - normal * dot(normal, tangent), across(normal));
  let b = cross(normal, t);
  return normalize(t * detail.x * strength + b * detail.y * strength + normal * max(detail.z, 0.2));
}
