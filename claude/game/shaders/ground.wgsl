struct GroundIn {
  @location(0) pos: vec3f,
  @location(1) normal: vec3f,
  @location(2) path: vec4f,
  @location(3) edge: vec4f,
}

struct GroundOut {
  @builtin(position) clip: vec4f,
  @location(0) world: vec3f,
  @location(1) normal: vec3f,
  @location(2) path: vec4f,
  @location(3) edge: vec4f,
  @location(4) now: vec4f,
  @location(5) before: vec4f,
}

@vertex fn ground_vertex(in: GroundIn) -> GroundOut {
  var out: GroundOut;
  out.world = in.pos;
  out.normal = in.normal;
  out.path = in.path;
  out.edge = in.edge;
  out.clip = frame.view_proj * vec4f(in.pos, 1.0);
  out.now = out.clip;
  out.before = frame.previous_view_proj * vec4f(in.pos, 1.0);
  return out;
}

fn grass_surface(world: vec3f, normal: vec3f, near: f32, mown: f32, path: vec2f) -> Surface {
  var s = plain_surface(normal);
  let uv = world.xz;
  let fine = untiled(uv * 0.42, 1, 0.17);
  let wide = textureSample(surface_colour, tiled, uv * 0.037, 1);
  let luma = dot(fine.colour.rgb, vec3f(0.35, 0.5, 0.15)) / 0.10;
  let patchy = layered_noise(uv * 0.035);
  let dry = smoothstep(0.42, 0.78, layered_noise(uv * 0.011 + 40.0) * 0.7 + patchy * 0.35);
  let lush = vec3f(0.058, 0.098, 0.022);
  let straw = vec3f(0.155, 0.142, 0.058);
  var colour = mix(lush, straw, dry * 0.72 + 0.10);
  colour *= mix(0.62, 1.32, clamp(luma * 0.5, 0.0, 1.0));
  colour *= mix(0.86, 1.16, clamp(dot(wide.rgb, vec3f(3.2)), 0.0, 1.0));
  let stripe = step(0.5, fract(path.y / 9.0));
  colour *= mix(1.0, mix(0.90, 1.10, stripe), mown);
  s.albedo = colour;
  s.roughness = mix(0.92, 0.78, fine.colour.a);
  s.normal = perturb(normal, vec3f(1.0, 0.0, 0.0), fine.normal, 0.9 * near);
  s.translucency = 0.25;
  return s;
}

fn segment_mask(value: f32, period: f32, duty: f32, width: f32) -> f32 {
  let p = fract(value / period) * period;
  return band(p, 0.0, duty * period, width) + band(p, period, period + duty * period, width);
}

@fragment fn ground_fragment(in: GroundOut) -> @location(0) vec4f {
  let n = normalize(in.normal);
  let d = in.path.x;
  let s_along = in.path.y;
  let a = abs(d);
  let distance = length(frame.eye.xyz - in.world);
  let near = clamp(1.4 - distance / 160.0, 0.25, 1.0);
  let half_width = frame.blob.x;
  let kerb_edge = half_width + 1.3;
  let kerb = in.edge.x;
  let runoff = in.edge.y;
  let barrier = in.edge.z;
  let pit = in.edge.w;
  let pw = max(fwidth(a), 0.0005);
  let length_width = max(fwidth(s_along), 0.0005);

  let mown = (1.0 - smoothstep(barrier - 0.5, barrier + 0.5, a)) * step(a, 100.0);
  var s = grass_surface(in.world, n, near, mown, vec2f(d, s_along));
  if (a > 60.0) {
    return vec4f(haze(shade(s, in.world, in.clip.xy), in.world), 1.0);
  }
  let travel = along_track(in.world, s_along);
  let uv = vec2f(d, s_along);
  let gravel = untiled(in.world.xz * 0.55, 2, 0.3);

  let is_road = 1.0 - smoothstep(half_width - pw, half_width + pw, a);
  let paved_runoff = smoothstep(0.30, 0.40, runoff + (noise(in.world.xz * 0.8) - 0.5) * 0.06);
  let runoff_limit = 14.0 + (noise(vec2f(s_along * 0.05, 2.0)) - 0.5) * 0.4;
  let in_asphalt = max(paved_runoff * (1.0 - smoothstep(runoff_limit - pw, runoff_limit + pw, a)), step(0.5, pit) * step(0.0, d));
  let ragged = (layered_noise(in.world.xz * 1.6) - 0.5) * 1.1;
  let in_gravel = paved_runoff * smoothstep(runoff_limit - pw, runoff_limit + pw, a) * (1.0 - smoothstep(barrier - 1.4, barrier - 1.1, a + ragged));
  let in_kerb = smoothstep(half_width - pw, half_width + pw, a) * (1.0 - smoothstep(kerb_edge - pw, kerb_edge + pw, a)) * smoothstep(0.02, 0.06, kerb);

  if (in_gravel > 0.0) {
    var g = plain_surface(perturb(n, vec3f(1.0, 0.0, 0.0), gravel.normal, 1.5 * near));
    let rake = sin((a + noise(vec2f(s_along * 0.1, 7.0)) * 0.5) * 9.0) * 0.5 + 0.5;
    g.albedo = pow(gravel.colour.rgb, vec3f(0.92)) * vec3f(1.25, 1.12, 0.92) * mix(0.86, 1.06, rake * near);
    g.roughness = 0.93;
    s.albedo = mix(s.albedo, g.albedo, in_gravel);
    s.normal = normalize(mix(s.normal, g.normal, in_gravel));
    s.translucency *= 1.0 - in_gravel;
  }

  let paved = max(is_road, in_asphalt);
  let worn = track_wear(d, s_along);
  if (paved > 0.0) {
    let r = road_surface(in.world, n, uv, worn, is_road, pit, near, vec2f(pw, length_width));
    s.albedo = mix(s.albedo, r.albedo, paved);
    s.roughness = mix(s.roughness, r.roughness, paved);
    s.normal = normalize(mix(s.normal, r.normal, paved));
    s.translucency *= 1.0 - paved;
  }

  if (in_kerb > 0.0) {
    let stripe_width = max(length_width, 0.004);
    let stripe = segment_mask(s_along, 2.4, 0.5, stripe_width);
    let filtered = mix(stripe, 0.5, smoothstep(0.6, 1.8, length_width));
    let scuffed = layered_noise(uv * vec2f(2.2, 0.7)) * 0.6 + noise(uv * vec2f(9.0, 3.0)) * 0.4;
    let used = smoothstep(0.36, 0.72, scuffed + (1.0 - smoothstep(half_width, kerb_edge, a)) * 0.18);
    var colour = mix(vec3f(0.66, 0.65, 0.62), vec3f(0.52, 0.018, 0.014), filtered);
    colour = mix(colour, vec3f(0.050, 0.047, 0.045), used * 0.62);
    let ridge = sin(s_along * 2.0 * PI / 0.30);
    let ridge_near = exp(-length_width * 16.0);
    colour *= mix(1.0, 0.86 + 0.14 * ridge, ridge_near);
    s.albedo = mix(s.albedo, colour, in_kerb);
    s.roughness = mix(s.roughness, 0.52, in_kerb);
    let along = normalize(cross(vec3f(0.0, 1.0, 0.0), n) + vec3f(1e-4, 0.0, 0.0));
    let slope = normalize(n + travel * cos(s_along * 2.0 * PI / 0.30) * 0.16 * ridge_near);
    s.normal = normalize(mix(s.normal, slope, in_kerb));
    s.translucency *= 1.0 - in_kerb;
  }
  s.coat_normal = n;
  return vec4f(haze(shade(s, in.world, in.clip.xy), in.world), 1.0);
}

fn along_track(world: vec3f, value: f32) -> vec3f {
  let gx = dpdx(value);
  let gy = dpdy(value);
  let direction = dpdx(world) * gx + dpdy(world) * gy;
  return direction / max(length(direction), 1e-6);
}
