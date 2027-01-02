struct NearTreeIn {
  @location(0) pos: vec3f,
  @location(1) normal: vec3f,
  @location(2) uv: vec2f,
  @location(3) extra: vec2f,
  @location(4) root: vec3f,
  @location(5) size: f32,
  @location(6) look: vec4f,
}

struct NearTreeOut {
  @builtin(position) clip: vec4f,
  @location(0) world: vec3f,
  @location(1) normal: vec3f,
  @location(2) uv: vec2f,
  @location(3) extra: vec2f,
  @location(4) @interpolate(flat) look: vec4f,
  @location(5) @interpolate(flat) fade: f32,
  @location(8) @interpolate(flat) root: f32,
  @location(6) now: vec4f,
  @location(7) before: vec4f,
}

fn tree_fade(root: vec3f) -> f32 {
  let reach = frame.viewport.z;
  if (reach <= 0.0) { return 1.0; }
  return smoothstep(reach * 0.82, reach, length(root.xz - frame.eye.xz));
}

fn swayed(p: vec3f, flex: f32, root: vec3f, time: f32) -> vec3f {
  let phase = dot(root.xz, vec2f(0.31, 0.47));
  let slow = sin(time * 0.9 + phase) + 0.5 * sin(time * 1.7 + phase * 1.3 + p.y * 0.3);
  let quick = sin(time * 4.3 + p.x * 1.9 + p.z * 1.4 + p.y * 1.1);
  return p + vec3f(0.85, 0.0, 0.4) * flex * (slow * 0.9 + quick * 0.30) + vec3f(0.0, 0.12, 0.0) * quick * flex;
}

@vertex fn near_tree_vertex(in: NearTreeIn) -> NearTreeOut {
  let s = sin(in.look.y);
  let c = cos(in.look.y);
  let turned = vec3f(in.pos.x * c - in.pos.z * s, in.pos.y, in.pos.z * c + in.pos.x * s) * in.size;
  var out: NearTreeOut;
  out.world = in.root + swayed(turned, in.extra.y * in.size, in.root, frame.options.z);
  let earlier = in.root + swayed(turned, in.extra.y * in.size, in.root, frame.options.z - 0.0167);
  out.normal = vec3f(in.normal.x * c - in.normal.z * s, in.normal.y, in.normal.z * c + in.normal.x * s);
  out.uv = in.uv;
  out.extra = in.extra;
  out.look = in.look;
  out.root = in.root.y;
  out.fade = min(2.0 - 2.0 * tree_fade(in.root), 1.0);
  out.clip = frame.view_proj * vec4f(out.world, 1.0);
  out.now = out.clip;
  out.before = frame.previous_view_proj * vec4f(earlier, 1.0);
  return out;
}

fn dyed(packed: f32) -> vec3f {
  let bits = u32(packed);
  return select(vec3f(vec3u(bits & 63u, (bits >> 6u) & 63u, (bits >> 12u) & 63u)) * (1.6 / 63.0), vec3f(1.0), bits == 0u);
}

fn season(look: vec4f) -> vec3f {
  let warm = mix(vec3f(0.49, 0.62, 0.48), vec3f(0.56, 0.63, 0.44), look.z);
  let town = select(vec3f(1.0), vec3f(0.60, 0.66, 0.62), frame.marks.w > 0.5);
  let parched = mix(vec3f(1.0), vec3f(1.04, 0.90, 0.70), smoothstep(0.1, 0.9, select(frame.hall.w, frame.hall.w - 4.0, frame.hall.w > 2.0)));
  let needles = select(vec3f(1.0), vec3f(0.56, 0.64, 0.62), look.x < 2.5);
  return needles * town * dyed(look.w) * parched * warm * mix(0.72, 1.08, hash21(vec2f(look.z * 91.0, 3.0)));
}

fn leaf_surface(colour: vec3f, normal: vec3f, open: f32) -> Surface {
  var s = plain_surface(normal);
  s.albedo = colour;
  s.roughness = 0.62;
  s.translucency = 0.42;
  s.emission = colour * vec3f(1.0, 0.82, 0.60) * frame.lens.w * 0.016;
  s.occlusion = open;
  s.coat_normal = normal;
  return s;
}

fn bark_tone(raw: vec3f, look: vec4f, up: f32, world: vec3f, level: f32) -> vec3f {
  let light = dot(raw, vec3f(0.30, 0.55, 0.15));
  let pine = mix(vec3f(0.80, 0.74, 0.70), vec3f(1.20, 0.82, 0.58), smoothstep(3.0, 9.0, up));
  let grey = mix(vec3f(0.92, 0.90, 0.84), vec3f(1.02, 0.86, 0.70), fract(look.z * 7.3));
  let tone = light * select(grey, pine, look.x < 2.5) * mix(0.55, 0.95, look.z);
  let moss = smoothstep(0.42, 0.70, noise(world.xz * 1.7 + world.y * 1.1)) * (1.0 - smoothstep(0.4, 3.2, up)) + max(level, 0.0) * 0.4;
  return mix(tone, light * vec3f(0.52, 0.70, 0.26), clamp(moss, 0.0, 1.0) * 0.6);
}

@fragment fn near_tree_fragment(in: NearTreeOut, @builtin(front_facing) front: bool) -> @location(0) vec4f {
  let sun_side = in.world + frame.sun_direction.xyz * 2.4;
  if (in.extra.y <= 0.0) {
    if (in.fade < 0.3) { discard; }
    let n = normalize(in.normal);
    let side = abs(n.x) > abs(n.z);
    let uv = select(in.world.xy, in.world.zy, side);
    let bark = textureSample(surface_colour, tiled, uv * 0.9, 16);
    let bumps = unpack_normal(textureSample(surface_normal, tiled, uv * 0.9, 16).xy);
    var s = plain_surface(perturb(n, select(vec3f(1.0, 0.0, 0.0), vec3f(0.0, 0.0, 1.0), side), bumps, 1.2));
    s.albedo = bark_tone(bark.rgb, in.look, in.world.y - in.root, in.world, n.y);
    s.roughness = 0.9;
    s.occlusion = in.extra.x;
    s.coat_normal = n;
    return vec4f(haze(shade_from(s, in.world, sun_side, in.clip.xy), in.world), 1.0);
  }
  let texel = textureSample(leaf_colour, clamped, in.uv);
  let width = max(fwidth(texel.a), 0.10);
  let alpha = clamp((texel.a - 0.42) / width + 0.5, 0.0, 1.0) * in.fade;
  if (alpha < 0.06) { discard; }
  let packed = textureSample(leaf_normal, clamped, in.uv).xyz * 2.0 - 1.0;
  let base = normalize(in.normal);
  let n = perturb(base, vec3f(0.94, 0.0, 0.34), vec3f(packed.xy * 1.1, 0.9), 1.0);
  let s = leaf_surface(mix(vec3f(grey(texel.rgb)), texel.rgb, 0.52) * season(in.look) * 1.10, n, mix(0.70, 1.0, in.extra.x * in.extra.x));
  return vec4f(haze(shade_from(s, in.world, sun_side, in.clip.xy), in.world), alpha);
}

@fragment fn near_tree_thin(in: NearTreeOut) -> Thin {
  if (in.fade < 0.5 || (in.extra.y > 0.0 && textureSample(leaf_colour, clamped, in.uv).a < 0.42)) { discard; }
  return Thin(vec4f(motion(in.now, in.before), encode_normal(normalize(in.normal))));
}
