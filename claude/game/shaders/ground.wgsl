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

struct Sampled {
  colour: vec4f,
  normal: vec3f,
}

fn unpack_normal(t: vec2f) -> vec3f {
  let xy = t * 2.0 - 1.0;
  return vec3f(xy, sqrt(max(1.0 - dot(xy, xy), 0.0)));
}

fn untiled(uv: vec2f, layer: i32, blend_scale: f32) -> Sampled {
  let dx = dpdx(uv);
  let dy = dpdy(uv);
  let k = noise(uv * blend_scale) * 8.0;
  let i = floor(k);
  let f = smoothstep(0.25, 0.75, fract(k));
  let offset_a = hash22(vec2f(i, 3.0 + f32(layer)));
  let offset_b = hash22(vec2f(i + 1.0, 3.0 + f32(layer)));
  let ca = textureSampleGrad(surface_colour, tiled, uv + offset_a, layer, dx, dy);
  let cb = textureSampleGrad(surface_colour, tiled, uv + offset_b, layer, dx, dy);
  let na = textureSampleGrad(surface_normal, tiled, uv + offset_a, layer, dx, dy).xy;
  let nb = textureSampleGrad(surface_normal, tiled, uv + offset_b, layer, dx, dy).xy;
  return Sampled(mix(ca, cb, f), unpack_normal(mix(na, nb, f)));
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
  let half_width = 7.5;
  let kerb_edge = 8.8;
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
  let asphalt = untiled(uv * 0.33, 0, 0.21);
  let wide = textureSample(surface_colour, tiled, uv.yx * 0.071 + 0.3, 0).rgb;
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
  if (paved > 0.0) {
    var r = plain_surface(n);
    let grain = dot(asphalt.colour.rgb, vec3f(0.333)) / 0.048;
    let mottled = layered_noise(vec2f(d * 0.6, s_along * 0.09));
    let resurfaced = step(0.5, hash21(vec2f(floor(s_along / 210.0), 4.0)));
    var base = mix(0.052, 0.066, resurfaced);
    base = mix(base, 0.092, 1.0 - is_road);
    base *= mix(0.80, 1.20, mottled) * mix(0.90, 1.10, dot(wide, vec3f(7.0)) * 0.5);
    var colour = vec3f(1.0, 0.985, 0.965) * base * mix(1.0, grain, 0.75 * near + 0.1);
    var rough = mix(0.74, 0.88, asphalt.colour.a);

    let line_offset = d - in.path.z;
    let braking = in.path.w;
    let groove_noise = noise(vec2f(d * 3.1, s_along * 0.021)) * 0.6 + noise(vec2f(d * 11.0, s_along * 0.05)) * 0.4;
    let groove = exp(-pow(line_offset / 1.75, 2.0)) * mix(0.55, 1.0, groove_noise);
    let rubber = clamp(groove * mix(0.66, 0.95, braking), 0.0, 1.0) * is_road;
    colour = mix(colour, vec3f(0.0165, 0.0165, 0.0175) * mix(1.0, grain, 0.5), rubber * 0.80);
    rough = mix(rough, 0.52, rubber * 0.75);

    let lane = floor(d / 0.34);
    let streak_id = hash22(vec2f(lane, floor(s_along / 70.0)));
    let streak_run = band(fract(s_along / 70.0), streak_id.x * 0.4, streak_id.x * 0.4 + 0.2 + streak_id.y * 0.4, 0.08);
    let tyre_track = band(fract(d / 0.34), 0.12, 0.88, 0.12);
    let skid = step(0.80 - braking * 0.35, streak_id.y) * streak_run * tyre_track * mix(0.12, 0.62, braking) * is_road * step(a, 6.9);
    colour = mix(colour, vec3f(0.012), skid);
    rough = mix(rough, 0.58, skid);

    let seam_lateral = min(abs(d - 0.15), abs(a - 3.8));
    let seam_wobble = (noise(vec2f(s_along * 0.7, 3.0)) - 0.5) * 0.02;
    let seam = 1.0 - smoothstep(0.008, 0.02 + pw, seam_lateral + seam_wobble);
    let joint = 1.0 - smoothstep(0.012, 0.03 + length_width, abs(fract(s_along / 210.0) * 210.0 - 105.0) - 0.0);
    colour *= 1.0 - 0.5 * max(seam * 0.6 * exp(-pw * 14.0), joint) * is_road;
    let crack = 1.0 - smoothstep(0.0, 0.012 + pw * 0.5, abs(layered_noise(uv * vec2f(0.55, 0.32) + 9.0) - 0.5) * 0.6);
    let crack_area = smoothstep(0.62, 0.72, noise(uv * vec2f(0.12, 0.03) + 30.0));
    colour = mix(colour, vec3f(0.018), crack * crack_area * 0.75 * exp(-pw * 20.0));

    let dust = (1.0 - is_road) * 0.35 + smoothstep(4.8, 7.5, a) * is_road * 0.22 * noise(uv * vec2f(1.3, 0.2));
    colour = mix(colour, vec3f(0.135, 0.122, 0.098), dust * 0.5);

    var paint = band(a, 7.30, 7.45, pw) * is_road;
    let start = s_along - 4.0;
    paint = max(paint, band(start, -0.25, 0.25, length_width) * is_road * step(a, 7.3));
    let grid_from_line = fract((s_along - 4.0) / 8.0) * 8.0;
    let grid_row = floor((frame.blob.w - s_along + 4.0) / 8.0);
    let on_grid = step(frame.blob.w - 88.0, s_along) * is_road;
    let slot = select(-3.2, 3.2, fract(grid_row * 0.5) > 0.25);
    let slot_x = abs(d - slot);
    paint = max(paint, on_grid * band(grid_from_line, 6.6, 6.78, length_width) * step(slot_x, 1.45));
    paint = max(paint, on_grid * band(slot_x, 1.33, 1.45, pw) * band(grid_from_line, 5.7, 6.78, length_width));
    if (pit > 0.5 && d > 0.0) {
      paint = max(paint, band(a, 15.8, 15.95, pw));
      paint = max(paint, band(a, 23.6, 23.75, pw));
      let box_line = abs(fract(s_along / 7.0) * 7.0 - 3.5);
      paint = max(paint, (1.0 - smoothstep(0.05, 0.06 + length_width, box_line)) * band(a, 23.7, 27.9, pw));
    }
    let wear = smoothstep(0.25, 0.75, layered_noise(uv * vec2f(4.0, 2.0)) + 0.22 - rubber * 0.35);
    paint *= mix(0.62, 1.0, wear);
    colour = mix(colour, vec3f(0.62, 0.62, 0.60) * mix(0.82, 1.05, grain * 0.5), paint);
    rough = mix(rough, 0.55, paint);

    r.albedo = colour;
    r.roughness = rough;
    r.normal = perturb(n, vec3f(1.0, 0.0, 0.0), asphalt.normal, mix(0.95, 0.45, max(rubber, paint)) * near);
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
    s.albedo = mix(s.albedo, colour * mix(0.8, 1.1, asphalt.colour.a), in_kerb);
    s.roughness = mix(s.roughness, 0.52, in_kerb);
    let along = normalize(cross(vec3f(0.0, 1.0, 0.0), n) + vec3f(1e-4, 0.0, 0.0));
    let slope = normalize(n + travel * cos(s_along * 2.0 * PI / 0.30) * 0.16 * ridge_near);
    s.normal = normalize(mix(s.normal, perturb(slope, along, asphalt.normal, 0.4 * near), in_kerb));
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
