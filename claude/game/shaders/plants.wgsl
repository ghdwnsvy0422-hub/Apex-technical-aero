struct PlantIn {
  @location(0) pos: vec3f,
  @location(1) size: f32,
  @location(2) look: vec4f,
}

struct TreeOut {
  @builtin(position) clip: vec4f,
  @location(0) world: vec3f,
  @location(1) uv: vec2f,
  @location(2) @interpolate(flat) look: vec4f,
  @location(3) @interpolate(flat) view: vec3f,
  @location(4) @interpolate(flat) right: vec3f,
  @location(5) now: vec4f,
  @location(6) before: vec4f,
  @location(7) @interpolate(flat) fade: f32,
}

const TREE_SPAN = array<f32, 8>(SPANS);

const FAR_SHADE: f32 = 0.42;
const FAR_SUNNY: f32 = 0.84;
const SHARP: f32 = 0.5;

fn place_tree(index: u32, plant: PlantIn, toward: vec3f) -> TreeOut {
  let corner = array<vec2f, 6>(vec2f(0.0, 0.0), vec2f(1.0, 0.0), vec2f(1.0, 1.0), vec2f(0.0, 0.0), vec2f(1.0, 1.0), vec2f(0.0, 1.0))[index];
  let flat_toward = normalize(vec3f(toward.x, 0.0, toward.z) + vec3f(1e-5, 0.0, 0.0));
  let right = normalize(cross(vec3f(0.0, 1.0, 0.0), flat_toward));
  let span = TREE_SPAN[u32(plant.look.x)] * plant.size;
  var out: TreeOut;
  out.world = plant.pos + right * (corner.x - 0.5) * span + vec3f(0.0, corner.y * span, 0.0);
  out.uv = vec2f(corner.x, 1.0 - corner.y);
  out.look = plant.look;
  let azimuth = atan2(flat_toward.x, flat_toward.z) + plant.look.y;
  let turn = fract(azimuth / (2.0 * PI)) * 8.0;
  out.view = vec3f(floor(turn), fract(turn), 0.0);
  out.right = right;
  out.fade = 1.0;
  return out;
}

@vertex fn tree_vertex(@builtin(vertex_index) index: u32, plant: PlantIn) -> TreeOut {
  let fade = tree_fade(plant.pos);
  var out = place_tree(index, plant, frame.eye.xyz - plant.pos);
  if (fade <= 0.0) { out.world = plant.pos; }
  out.fade = min(2.0 * fade, 1.0);
  out.clip = frame.view_proj * vec4f(out.world, 1.0);
  out.now = out.clip;
  out.before = frame.previous_view_proj * vec4f(out.world, 1.0);
  return out;
}

@vertex fn tree_shadow_vertex(@builtin(vertex_index) index: u32, plant: PlantIn) -> TreeOut {
  var out = place_tree(index, plant, frame.sun_direction.xyz);
  out.clip = frame.view_proj * vec4f(out.world, 1.0);
  return out;
}

fn tree_uv(uv: vec2f, view: f32, row: f32) -> vec2f {
  let inner = clamp(uv, vec2f(0.004), vec2f(0.996));
  return (vec2f(view - 8.0 * floor(view / 8.0), row) + inner) / vec2f(8.0, 8.0);
}

fn tree_alpha(in: TreeOut) -> vec4f {
  let blend = smoothstep(0.35, 0.65, in.view.y);
  let dx = dpdx(in.uv) * SHARP / vec2f(8.0, 8.0);
  let dy = dpdy(in.uv) * SHARP / vec2f(8.0, 8.0);
  let a = textureSampleGrad(tree_colour, clamped, tree_uv(in.uv, in.view.x, in.look.x), dx, dy);
  let b = textureSampleGrad(tree_colour, clamped, tree_uv(in.uv, in.view.x + 1.0, in.look.x), dx, dy);
  return mix(a, b, blend);
}

@fragment fn tree_shadow_fragment(in: TreeOut) {
  if (tree_alpha(in).a < 0.4) { discard; }
}

@fragment fn tree_fragment(in: TreeOut) -> @location(0) vec4f {
  var texel = tree_alpha(in);
  let place = in.uv * TREE_SPAN[u32(in.look.x)] + in.look.zz * 97.0;
  let grain = fwidth(place.y);
  let tuft = noise(place * 1.7) * 0.55 + mix(noise(place * 5.1), 0.5, smoothstep(0.08, 0.20, grain)) * 0.45;
  texel.a -= smoothstep(0.50, 0.20, tuft) * 0.55 * (1.0 - smoothstep(0.25, 0.60, grain));
  let close = 1.0 - smoothstep(0.035, 0.12, grain);
  var leaf = Chips(0.5, 0.3, vec2f(0.0));
  if (close > 0.0 && texel.a > 0.02) {
    leaf = chips(place * vec2f(0.8, 1.15) + (noise(place * 1.3) - 0.5) * 0.5, 0.24, 21.0);
    texel.a += (leaf.tone - 0.62) * 0.75 * close * (1.0 - smoothstep(0.75, 1.0, texel.a));
    texel = vec4f(texel.rgb * mix(1.0, mix(0.55, 1.45, leaf.tone * leaf.tone) * mix(0.72, 1.0, smoothstep(0.0, 0.25, leaf.gap)), close), texel.a);
  }
  let width = max(fwidth(texel.a), 0.30);
  let alpha = clamp((texel.a - 0.40) / width + 0.5, 0.0, 1.0) * in.fade;
  if (alpha < 0.05) { discard; }
  let relief = textureSampleLevel(tree_normal, clamped, tree_uv(in.uv, in.view.x + step(0.5, in.view.y), in.look.x), 0.5);
  let packed = relief.xyz * 2.0 - 1.0 + vec3f(leaf.lean * 0.9 + leaf.tone - 0.5, 0.0) * close;
  let forward = cross(in.right, vec3f(0.0, 1.0, 0.0));
  let bulge = vec3f((in.uv.x - 0.5) * 1.6, (0.55 - in.uv.y) * 1.2, 0.55);
  let mixed = normalize(packed * 0.95 + bulge * 0.25);
  let n = normalize(in.right * mixed.x + vec3f(0.0, 1.0, 0.0) * mixed.y + forward * mixed.z);
  let open = mix(0.62, 1.0, relief.a);
  let lit = mix(0.30, 1.46, relief.a) * mix(0.62, 1.30, tuft);
  let around = normalize(in.right * bulge.x * 1.5 + vec3f(0.0, 1.0, 0.0) * bulge.y * 1.3 + forward * 0.35);
  let facet = normalize(in.right * packed.x + vec3f(0.0, 1.0, 0.0) * packed.y + forward * packed.z);
  let sunward = smoothstep(-0.55, 0.75, dot(around, frame.sun_direction.xyz) * 0.55 + (dot(facet, frame.sun_direction.xyz) - 0.20) * 1.1);
  let s = leaf_surface(mix(vec3f(grey(texel.rgb)), texel.rgb, 0.55) * season(in.look) * lit * mix(FAR_SHADE, FAR_SUNNY, sunward), n, open);
  let ahead = in.world + frame.sun_direction.xyz * TREE_SPAN[u32(in.look.x)] * 0.42;
  let colour = haze(shade_from(s, in.world, ahead, in.clip.xy), in.world);
  return vec4f(colour, alpha);
}

struct GrassOut {
  @builtin(position) clip: vec4f,
  @location(0) world: vec3f,
  @location(1) normal: vec3f,
  @location(2) shade: vec3f,
}

@vertex fn grass_vertex(@builtin(vertex_index) index: u32, plant: PlantIn) -> GrassOut {
  let blade = index / 3u;
  let corner = index % 3u;
  let seed = hash22(vec2f(plant.look.y * 13.7 + f32(blade) * 7.1, plant.look.z * 91.3));
  let angle = plant.look.y + f32(blade) * 2.1 + seed.x;
  let out_direction = vec3f(cos(angle), 0.0, sin(angle));
  let side = vec3f(-out_direction.z, 0.0, out_direction.x);
  let distance = length(plant.pos - frame.eye.xyz);
  let fade = 1.0 - smoothstep(55.0, 80.0, distance);
  let height = plant.size * mix(0.65, 1.25, seed.y) * fade;
  let level = array<f32, 3>(0.0, 0.0, 1.0)[corner];
  let edge = array<f32, 3>(-1.0, 1.0, 0.0)[corner];
  let sway = sin(frame.options.z * 2.1 + plant.pos.x * 0.7 + plant.pos.z * 0.9) * 0.10;
  let width = mix(0.0028, 0.0050, seed.x) * (1.0 + distance * 0.085) * (1.0 - level * 0.35);
  let lean = mix(0.25, 0.8, seed.x) + sway;
  let base = plant.pos + out_direction * (0.015 + 0.10 * seed.y);
  var out: GrassOut;
  out.world = base + vec3f(0.0, height * level, 0.0) + out_direction * (lean * height * level * level) + side * edge * width;
  out.normal = normalize(vec3f(0.0, 1.0, 0.0) + out_direction * 0.35 + side * edge * 0.25);
  let tone = turf_tone(clamp(turf_dryness(plant.pos.xz) + (plant.look.z - 0.5) * 0.45, 0.0, 1.0));
  out.shade = tone * mix(0.40, 1.50, level) * mix(0.8, 1.2, seed.y);
  out.clip = frame.view_proj * vec4f(out.world, 1.0);
  return out;
}

@fragment fn grass_fragment(in: GrassOut) -> @location(0) vec4f {
  let n = normalize(in.normal);
  var s = plain_surface(n);
  s.albedo = in.shade;
  s.roughness = 0.7;
  s.translucency = 0.6;
  return vec4f(haze(shade(s, in.world, in.clip.xy), in.world), 1.0);
}
