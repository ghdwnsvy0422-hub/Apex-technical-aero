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
}

const TREE_SPAN = array<f32, 6>(SPANS);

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
  return out;
}

@vertex fn tree_vertex(@builtin(vertex_index) index: u32, plant: PlantIn) -> TreeOut {
  var out = place_tree(index, plant, frame.eye.xyz - plant.pos);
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
  return (vec2f(view - 8.0 * floor(view / 8.0), row) + inner) / vec2f(8.0, 6.0);
}

fn tree_alpha(in: TreeOut) -> vec4f {
  let blend = smoothstep(0.35, 0.65, in.view.y);
  let dx = dpdx(in.uv) / vec2f(8.0, 6.0);
  let dy = dpdy(in.uv) / vec2f(8.0, 6.0);
  let a = textureSampleGrad(tree_colour, clamped, tree_uv(in.uv, in.view.x, in.look.x), dx, dy);
  let b = textureSampleGrad(tree_colour, clamped, tree_uv(in.uv, in.view.x + 1.0, in.look.x), dx, dy);
  return mix(a, b, blend);
}

@fragment fn tree_shadow_fragment(in: TreeOut) {
  if (tree_alpha(in).a < 0.4) { discard; }
}

@fragment fn tree_fragment(in: TreeOut) -> @location(0) vec4f {
  let texel = tree_alpha(in);
  let width = max(fwidth(texel.a), 0.08);
  let alpha = clamp((texel.a - 0.38) / width + 0.5, 0.0, 1.0);
  if (alpha < 0.05) { discard; }
  let packed = textureSampleLevel(tree_normal, clamped, tree_uv(in.uv, in.view.x + step(0.5, in.view.y), in.look.x), 0.5).xyz * 2.0 - 1.0;
  let forward = cross(in.right, vec3f(0.0, 1.0, 0.0));
  let bulge = vec3f((in.uv.x - 0.5) * 1.6, (0.55 - in.uv.y) * 1.2, 0.55);
  let mixed = normalize(packed * 0.55 + bulge * 0.75);
  let n = normalize(in.right * mixed.x + vec3f(0.0, 1.0, 0.0) * mixed.y + forward * mixed.z);
  var s = plain_surface(n);
  let season = mix(vec3f(0.80, 0.92, 0.66), vec3f(1.12, 1.02, 0.62), in.look.z);
  s.albedo = texel.rgb * season * mix(0.62, 0.95, hash21(vec2f(in.look.z * 91.0, 3.0)));
  s.roughness = 0.85;
  s.translucency = 0.6;
  let depth = smoothstep(0.0, 0.55, length(in.uv - vec2f(0.5, 0.45)));
  s.occlusion = mix(0.42, 1.0, depth) * mix(1.0, 0.55, smoothstep(0.55, 1.0, in.uv.y));
  s.coat_normal = n;
  let colour = haze(shade(s, in.world, in.clip.xy), in.world);
  return vec4f(colour, alpha);
}

struct GrassOut {
  @builtin(position) clip: vec4f,
  @location(0) world: vec3f,
  @location(1) normal: vec3f,
  @location(2) shade: vec3f,
}

@vertex fn grass_vertex(@builtin(vertex_index) index: u32, plant: PlantIn) -> GrassOut {
  let blade = index / 9u;
  let corner = index % 9u;
  let seed = hash22(vec2f(plant.look.y * 13.7 + f32(blade) * 7.1, plant.look.z * 91.3));
  let angle = plant.look.y + f32(blade) * 2.1 + seed.x;
  let out_direction = vec3f(cos(angle), 0.0, sin(angle));
  let side = vec3f(-out_direction.z, 0.0, out_direction.x);
  let distance = length(plant.pos - frame.eye.xyz);
  let fade = 1.0 - smoothstep(55.0, 80.0, distance);
  let height = plant.size * mix(0.65, 1.25, seed.y) * fade;
  let level = array<f32, 9>(0.0, 0.0, 0.55, 0.0, 0.55, 0.55, 0.55, 0.55, 1.0)[corner];
  let edge = array<f32, 9>(-1.0, 1.0, -1.0, 1.0, 1.0, -1.0, -1.0, 1.0, 0.0)[corner];
  let sway = sin(frame.options.z * 2.1 + plant.pos.x * 0.7 + plant.pos.z * 0.9) * 0.10;
  let width = mix(0.0022, 0.0040, seed.x) * (1.0 + distance * 0.085) * (1.0 - level * 0.35);
  let lean = mix(0.25, 0.8, seed.x) + sway;
  let base = plant.pos + out_direction * (0.02 + 0.03 * seed.y);
  var out: GrassOut;
  out.world = base + vec3f(0.0, height * level, 0.0) + out_direction * (lean * height * level * level) + side * edge * width;
  out.normal = normalize(vec3f(0.0, 1.0, 0.0) + out_direction * 0.35 + side * edge * 0.25);
  let dry = smoothstep(0.42, 0.78, layered_noise(plant.pos.xz * 0.011 + 40.0) * 0.7 + layered_noise(plant.pos.xz * 0.035) * 0.35);
  let tone = mix(vec3f(0.064, 0.118, 0.022), vec3f(0.19, 0.17, 0.066), clamp(dry * 0.72 + 0.06 + (plant.look.z - 0.5) * 0.3, 0.0, 1.0));
  out.shade = tone * mix(0.42, 1.25, level) * mix(0.8, 1.2, seed.y);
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
