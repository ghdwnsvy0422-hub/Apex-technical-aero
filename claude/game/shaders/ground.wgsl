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

fn turf_dryness(xz: vec2f) -> f32 {
  let broad = noise(xz * 0.011 + 40.0) * 0.6 + noise(xz * 0.043 + 9.0) * 0.4;
  let close = noise(xz * 0.31 + 3.0) * 0.6 + noise(xz * 1.13) * 0.4;
  return clamp(smoothstep(0.30, 0.86, broad) * 0.78 + (close - 0.5) * 0.55, 0.0, 1.0);
}

fn turf_tone(dry: f32) -> vec3f {
  let lush = vec3f(0.034, 0.056, 0.016);
  let middle = vec3f(0.076, 0.088, 0.030);
  let straw = vec3f(0.185, 0.155, 0.080);
  return mix(mix(lush, middle, smoothstep(0.0, 0.5, dry)), straw, smoothstep(0.45, 1.0, dry));
}

fn bare_soil(xz: vec2f) -> f32 {
  let spots = noise(xz * 0.17 + 60.0) * 0.55 + noise(xz * 0.71 + 21.0) * 0.30 + noise(xz * 2.9) * 0.15;
  return smoothstep(0.66, 0.78, spots);
}

fn soil(xz: vec2f, normal: vec3f, near: f32, layer: i32) -> Surface {
  let earth = untiled(xz * 0.45, layer, 0.19);
  var s = plain_surface(perturb(normal, vec3f(1.0, 0.0, 0.0), earth.normal, 1.3 * near));
  let grain = grey(earth.colour.rgb) / max(grey(mean_colour(layer)), 1e-3);
  s.albedo = mix(vec3f(0.128, 0.098, 0.064), mean_colour(layer), 0.35) * clamp(grain, 0.35, 1.9);
  s.roughness = 0.94;
  return s;
}

fn lay(under: Surface, over: Surface, amount: f32) -> Surface {
  var s = under;
  s.albedo = mix(under.albedo, over.albedo, amount);
  s.roughness = mix(under.roughness, over.roughness, amount);
  s.normal = normalize(mix(under.normal, over.normal, amount));
  s.translucency = mix(under.translucency, over.translucency, amount);
  s.occlusion = mix(under.occlusion, over.occlusion, amount);
  return s;
}

fn grass_surface(world: vec3f, normal: vec3f, near: f32, mown: f32, path: vec2f, floor_share: f32) -> Surface {
  let xz = world.xz;
  let close = untiled(xz * 0.62, 7, 0.17);
  let wide = textureSample(surface_colour, tiled, xz * 0.071, 1).rgb;
  let grain = grey(close.colour.rgb) / max(grey(mean_colour(7)), 1e-3);
  let patchy = grey(wide) / max(grey(mean_colour(1)), 1e-3);
  let greener = clamp((wide.g - wide.r) * 3.0 + 0.5, 0.0, 1.0);
  let dry = clamp(turf_dryness(xz) + (0.45 - greener) * 0.35 + (grain - 1.0) * 0.16 * near - mown * 0.06, 0.0, 1.0);
  var s = plain_surface(perturb(normal, vec3f(1.0, 0.0, 0.0), close.normal, 1.1 * near));
  var colour = turf_tone(dry);
  let blades = noise(xz * vec2f(31.0, 27.0)) * 0.6 + noise(xz * vec2f(67.0, 73.0)) * 0.4;
  colour *= mix(1.0, clamp(grain, 0.35, 1.8), 0.55 * near + 0.15);
  colour *= mix(1.0, mix(0.50, 1.45, blades), near * near * 0.75);
  colour *= mix(1.0, clamp(patchy, 0.5, 1.6), 0.60);
  let stripe = smoothstep(0.42, 0.58, abs(fract(path.y / 11.0 + noise(path * vec2f(0.4, 0.05)) * 0.05) - 0.5) * 2.0);
  colour *= mix(1.0, mix(0.90, 1.09, stripe), mown);
  s.albedo = colour;
  s.roughness = 0.88;
  s.translucency = 0.30;
  let earth = soil(xz, normal, near, 8);
  s = lay(s, earth, clamp(bare_soil(xz) * mix(0.75, 0.45, mown), 0.0, 1.0));
  if (floor_share > 0.0) {
    var litter = soil(xz * 0.8, normal, near, 8);
    litter.albedo *= vec3f(0.62, 0.58, 0.50) * mix(0.7, 1.2, noise(xz * 0.4));
    s = lay(s, litter, smoothstep(0.25, 0.75, floor_share + (noise(xz * 0.35) - 0.5) * 0.5) * 0.85);
  }
  return s;
}

fn ripples(p: vec2f, distance: f32) -> vec3f {
  let time = frame.options.z;
  var slope = vec2f(0.0);
  var scale = 0.16;
  var height = 0.085;
  var drift = vec2f(0.6, 0.35);
  for (var i = 0; i < 5; i++) {
    let q = p * scale + drift * time * sqrt(scale) * 0.9;
    let e = 0.08;
    let here = noise(q);
    let fade = exp(-distance * scale * 0.0045);
    slope += vec2f(noise(q + vec2f(e, 0.0)) - here, noise(q + vec2f(0.0, e)) - here) / e * scale * height * fade;
    scale *= 2.13;
    height *= 0.50;
    drift = vec2f(-drift.y, drift.x) * 1.12;
  }
  return normalize(vec3f(-slope.x, 1.0, -slope.y));
}

fn water_surface(world: vec3f, pool: f32) -> Surface {
  let distance = length(frame.eye.xyz - world);
  var s = plain_surface(ripples(world.xz * mix(1.0, 2.2, pool), distance));
  let deep = mix(vec3f(0.004, 0.022, 0.030), vec3f(0.003, 0.034, 0.040), noise(world.xz * 0.02));
  s.albedo = mix(deep, vec3f(0.05, 0.30, 0.36), pool);
  s.roughness = mix(0.07, 0.22, smoothstep(80.0, 1500.0, distance));
  return s;
}

fn paving_surface(world: vec3f, normal: vec3f, near: f32) -> Surface {
  let slab = untiled(world.xz * 0.42, 11, 0.06);
  var s = plain_surface(perturb(normal, vec3f(1.0, 0.0, 0.0), slab.normal, 0.8 * near));
  let grain = grey(slab.colour.rgb) / max(grey(mean_colour(11)), 1e-3);
  let wide = layered_noise(world.xz * 0.13);
  s.albedo = mix(vec3f(0.245, 0.225, 0.195), vec3f(0.29, 0.275, 0.25), wide) * clamp(grain, 0.45, 1.5);
  let gum = smoothstep(0.80, 0.86, noise(world.xz * 5.3)) * 0.35 + smoothstep(0.60, 0.80, noise(world.xz * 0.6)) * 0.22;
  s.albedo *= 1.0 - gum * near;
  s.roughness = 0.80;
  return s;
}

fn tarmac_surface(world: vec3f, normal: vec3f, near: f32) -> Surface {
  let stone = untiled(world.xz * 0.5, 4, 0.21);
  var s = plain_surface(perturb(normal, vec3f(1.0, 0.0, 0.0), stone.normal, 0.8 * near));
  let grain = grey(stone.colour.rgb) / max(grey(mean_colour(4)), 1e-3);
  s.albedo = vec3f(0.088, 0.087, 0.086) * clamp(grain, 0.5, 1.6) * mix(0.75, 1.2, layered_noise(world.xz * 0.09));
  s.roughness = 0.86;
  return s;
}

fn city_ground(in: GroundOut, n: vec3f, near: f32) -> Surface {
  if (in.path.x > 2500.0) { return water_surface(in.world, in.edge.x); }
  if (in.path.x > 1500.0) {
    if (in.edge.x > 0.5) { return paving_surface(in.world, n, near); }
    return tarmac_surface(in.world, n, near);
  }
  var s = paving_surface(in.world, n, near);
  let steep = 1.0 - smoothstep(0.72, 0.86, n.y);
  let green = grass_surface(in.world, n, near, 0.0, vec2f(1000.0, 0.0), 0.25);
  let wooded = smoothstep(0.35, 0.65, in.edge.x + (noise(in.world.xz * 0.5) - 0.5) * 0.3);
  s = lay(s, green, wooded);
  if (steep > 0.0) {
    let rock = untiled(vec2f(in.world.x + in.world.z, in.world.y * 1.6) * 0.16, 13, 0.2);
    var cliff = plain_surface(n);
    cliff.albedo = vec3f(0.30, 0.27, 0.22) * clamp(grey(rock.colour.rgb) / max(grey(mean_colour(13)), 1e-3), 0.4, 1.6);
    cliff.albedo = mix(cliff.albedo, vec3f(0.045, 0.065, 0.025), smoothstep(0.45, 0.65, layered_noise(in.world.xz * 0.11 + in.world.y * 0.07)) * 0.85);
    cliff.roughness = 0.92;
    s = lay(s, cliff, steep);
  }
  let distant = smoothstep(500.0, 1400.0, length(frame.eye.xyz - in.world));
  if (distant > 0.0) {
    let trees = layered_noise(in.world.xz * 0.035);
    let hill = mix(vec3f(0.030, 0.046, 0.020), vec3f(0.17, 0.155, 0.115), smoothstep(0.48, 0.72, trees + (0.8 - n.y) * 0.5));
    s.albedo = mix(s.albedo, hill, distant * in.edge.x);
  }
  return s;
}

fn fallen_leaves(xz: vec2f, share: f32) -> vec4f {
  let q = xz / 0.16;
  let id = floor(q);
  let pick = hash22(id + 71.0);
  if (pick.x > share) { return vec4f(0.0); }
  let turn = pick.y * 6.283;
  let from_centre = fract(q) - mix(vec2f(0.28), vec2f(0.72), hash22(id * 1.3 + 5.0));
  let r = vec2f(from_centre.x * cos(turn) + from_centre.y * sin(turn), from_centre.y * cos(turn) - from_centre.x * sin(turn));
  let shape = length(r * vec2f(1.0, 1.9 + 1.5 * abs(r.x) * 4.0));
  let tone = mix(vec3f(0.19, 0.105, 0.030), vec3f(0.085, 0.045, 0.020), hash21(id + 3.0));
  return vec4f(mix(tone, vec3f(0.22, 0.17, 0.035), step(0.8, hash21(id + 9.0))), 1.0 - smoothstep(0.15, 0.19, shape));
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

  let street = frame.marks.w > 0.5;
  if (street && a > 900.0) {
    var c = city_ground(in, n, near);
    c.coat_normal = n;
    return vec4f(haze(shade(c, in.world, in.clip.xy), in.world), 1.0);
  }
  let mown = (1.0 - smoothstep(barrier - 0.5, barrier + 0.5, a)) * step(a, 100.0);
  let wild = !street && a > 60.0;
  var s = grass_surface(in.world, n, near, mown, vec2f(d, s_along), select(0.0, in.edge.x, wild));
  if (street) { s = paving_surface(in.world, n, near); }
  if (wild) {
    return vec4f(haze(shade(s, in.world, in.clip.xy), in.world), 1.0);
  }
  let travel = along_track(in.world, s_along);
  let uv = vec2f(d, s_along);
  let gravel = untiled(in.world.xz * 0.55, 2, 0.3);
  let worn = track_wear(d, s_along);

  let frayed = (noise(in.world.xz * 2.3) - 0.5) * 0.22 + (noise(in.world.xz * 9.0) - 0.5) * 0.10;
  let is_road = 1.0 - smoothstep(half_width - pw, half_width + pw, a);
  let paved_runoff = smoothstep(0.30, 0.40, runoff + (noise(in.world.xz * 0.8) - 0.5) * 0.06);
  let runoff_limit = 14.0 + (noise(vec2f(s_along * 0.05, 2.0)) - 0.5) * 0.4;
  let street_side = select(0.0, 1.0 - smoothstep(barrier + 0.3 - pw, barrier + 0.3 + pw, a), street);
  let in_asphalt = max(max(paved_runoff * (1.0 - smoothstep(runoff_limit - pw, runoff_limit + pw, a)), step(0.5, pit) * step(0.0, d)), street_side);
  let ragged = (layered_noise(in.world.xz * 1.6) - 0.5) * 1.1;
  let in_gravel = select(1.0, 0.0, street) * paved_runoff * smoothstep(runoff_limit - pw, runoff_limit + pw, a) * (1.0 - smoothstep(barrier - 1.4, barrier - 1.1, a + ragged));
  let in_kerb = smoothstep(half_width - pw, half_width + pw, a) * (1.0 - smoothstep(kerb_edge - pw, kerb_edge + pw, a)) * smoothstep(0.02, 0.06, kerb);

  let beyond = a - barrier;
  let outer_edge = select(half_width, kerb_edge, kerb > 0.05);
  let verge = 1.0 - smoothstep(0.05, 0.75, a - outer_edge + frayed * 1.6);
  let foot = exp(-abs(beyond) * 3.2) * 0.55;
  let service = band(beyond + frayed * 2.4, 1.3, 4.1, 0.35) * (1.0 - step(0.5, pit));
  let ridden = max(verge * 0.92, clamp(worn.x * 1.6 + worn.y * 0.8, 0.0, 1.0) * step(a, barrier));
  if (!street && max(max(ridden, foot), service) > 0.01) {
    let dirt = soil(in.world.xz, n, near, 8);
    s = lay(s, dirt, clamp(max(ridden, foot), 0.0, 1.0));
    var track = soil(in.world.xz, n, near, 17);
    let rut = 1.0 - smoothstep(0.18, 0.42, abs(abs(beyond - 2.7) - 0.78));
    track.albedo *= mix(1.15, 0.85, rut);
    let tuft = (1.0 - rut) * smoothstep(0.45, 0.75, noise(in.world.xz * 1.7)) * 0.7;
    s = lay(s, track, service * (1.0 - tuft));
  }

  if (in_gravel > 0.0) {
    let coarse = untiled(in.world.xz * 0.23 + 5.0, 2, 0.3);
    var g = plain_surface(perturb(n, vec3f(1.0, 0.0, 0.0), normalize(gravel.normal + coarse.normal * vec3f(0.6, 0.6, 0.0)), 1.7 * near));
    let rake = sin((a + noise(vec2f(s_along * 0.1, 7.0)) * 0.5) * 9.0) * 0.5 + 0.5;
    let stones = grey(gravel.colour.rgb) / max(grey(mean_colour(2)), 1e-3) * mix(1.0, grey(coarse.colour.rgb) / max(grey(mean_colour(2)), 1e-3), 0.5);
    g.albedo = vec3f(0.330, 0.275, 0.198) * clamp(stones, 0.30, 1.75) * mix(0.84, 1.06, rake * near);
    g.albedo *= mix(0.80, 1.10, layered_noise(in.world.xz * 0.21));
    let ploughed = smoothstep(0.62, 0.70, noise(vec2f(d * 0.55 - s_along * 0.10, s_along * 0.018 + 5.0)));
    g.albedo *= 1.0 - 0.28 * ploughed;
    g.roughness = 0.94;
    g.occlusion = mix(1.0, clamp(0.35 + stones * 0.6, 0.3, 1.0), near);
    s = lay(s, g, in_gravel);
  }

  let paved = max(is_road, in_asphalt);
  if (paved > 0.0) {
    var r = road_surface(in.world, n, uv, worn, is_road, pit, near, vec2f(pw, length_width));
    let painted = band(a, kerb_edge + 0.35, kerb_edge + 1.75, pw) * in_asphalt * step(0.05, kerb) * (1.0 - step(0.5, pit)) * select(1.0, 0.0, street);
    let chipped = smoothstep(0.28, 0.60, layered_noise(uv * vec2f(3.1, 1.3)) + 0.12 - worn.x * 0.6);
    let slant = segment_mask(s_along + a * 1.0, 3.2, 0.5, max(length_width + pw, 0.004));
    let tint = mix(vec3f(0.035, 0.085, 0.27), vec3f(0.52, 0.52, 0.50), slant);
    r.albedo = mix(r.albedo, tint * mix(0.75, 1.05, layered_noise(uv * 1.7)), painted * chipped * 0.92);
    r.roughness = mix(r.roughness, 0.55, painted * chipped);
    s = lay(s, r, paved);
    let grit = select(1.0, 0.0, street) * (1.0 - is_road) * smoothstep(runoff_limit - 1.6, runoff_limit, a) * step(pit, 0.5);
    let scatter = smoothstep(0.62, 0.70, noise(in.world.xz * 21.0)) * grit * near;
    s.albedo = mix(s.albedo, vec3f(0.27, 0.225, 0.165), scatter);
  }

  let apron = select(1.0, 0.0, street) * band(a, kerb_edge, kerb_edge + 1.35 + frayed * 0.25, pw) * step(0.05, kerb) * (1.0 - in_asphalt) * (1.0 - in_gravel);
  if (apron > 0.0) {
    let slab = untiled(uv * 0.55, 14, 0.2);
    let grain = grey(slab.colour.rgb) / max(grey(mean_colour(14)), 1e-3);
    var c = plain_surface(perturb(n, vec3f(1.0, 0.0, 0.0), slab.normal, 0.9 * near));
    let flake = noise(uv * vec2f(19.0, 13.0)) * 0.14 + noise(uv * vec2f(57.0, 43.0)) * 0.08 * near;
    let chipped = smoothstep(0.52, 0.60, layered_noise(uv * vec2f(2.7, 1.1)) * 0.62 + grain * 0.22 + flake - worn.x * 0.5);
    c.albedo = mix(vec3f(0.245, 0.232, 0.205) * clamp(grain, 0.5, 1.5), vec3f(0.022, 0.088, 0.036) * mix(0.70, 1.2, layered_noise(uv * 0.9)), chipped * 0.90);
    let gap = abs(fract(s_along / 4.8) - 0.5) * 4.8;
    c.albedo *= 1.0 - 0.7 * (1.0 - smoothstep(0.012, 0.03 + length_width, 2.4 - gap));
    c.albedo = mix(c.albedo, vec3f(0.020), worn.x * 0.75);
    c.albedo = mix(c.albedo, vec3f(0.150, 0.118, 0.080), smoothstep(kerb_edge + 0.7, kerb_edge + 1.35, a + frayed) * 0.75);
    c.roughness = 0.78;
    s = lay(s, c, apron);
  }

  if (in_kerb > 0.0) {
    let across = (a - half_width) / 1.3;
    let stripe = segment_mask(s_along, 2.4, 0.5, max(length_width, 0.004));
    let filtered = mix(stripe, 0.5, smoothstep(0.6, 1.8, length_width));
    let slab = untiled(uv * 0.6, 14, 0.2);
    let grain = grey(slab.colour.rgb) / max(grey(mean_colour(14)), 1e-3);
    let scuffed = layered_noise(uv * vec2f(2.2, 0.7)) * 0.6 + noise(uv * vec2f(9.0, 3.0)) * 0.4;
    let flake = noise(uv * vec2f(23.0, 17.0)) * 0.10 + noise(uv * vec2f(61.0, 53.0)) * 0.06 * near;
    let chips = smoothstep(0.62, 0.66, layered_noise(uv * vec2f(5.0, 3.4)) * 0.62 + scuffed * 0.30 + flake + (1.0 - grain) * 0.10);
    let period = fract(s_along / 0.30);
    let ridge_near = exp(-length_width * 14.0);
    let ramp = smoothstep(0.0, 0.72, period) * (1.0 - smoothstep(0.80, 1.0, period));
    let crest = smoothstep(0.55, 0.78, period) * (1.0 - smoothstep(0.80, 0.92, period));
    let faded = mix(vec3f(0.62, 0.60, 0.56), vec3f(0.43, 0.030, 0.020), filtered);
    var colour = mix(faded, faded * 0.72 + vec3f(0.05, 0.045, 0.04), layered_noise(uv * vec2f(0.8, 0.3)));
    colour = mix(colour, vec3f(0.235, 0.222, 0.200) * clamp(grain, 0.5, 1.5), chips * 0.85);
    let used = smoothstep(0.30, 0.68, scuffed * 0.8 + (1.0 - across) * 0.24 + worn.x * 0.4);
    let on_top = mix(1.0, 0.45 + 0.85 * crest, ridge_near);
    colour = mix(colour, vec3f(0.034, 0.032, 0.031), clamp(used * 0.60 * on_top, 0.0, 0.92));
    colour *= mix(1.0, 0.55 + 0.45 * ramp, ridge_near);
    let gap = 1.2 - abs(fract(s_along / 2.4) - 0.5) * 2.4;
    let joint = max(1.0 - smoothstep(0.010, 0.022 + length_width, gap), 1.0 - smoothstep(0.012, 0.03 + pw, a - half_width));
    colour *= 1.0 - joint * 0.75 * exp(-length_width * 6.0);
    colour = mix(colour, vec3f(0.150, 0.120, 0.085), smoothstep(0.72, 1.05, across + frayed * 0.8) * 0.5);
    var k = plain_surface(n);
    k.albedo = colour;
    k.roughness = mix(0.72, 0.52, used);
    let rise = select(-1.5, 0.7, period < 0.80) * smoothstep(0.0, 0.10, period);
    k.normal = perturb(normalize(n - travel * rise * 0.22 * ridge_near), vec3f(1.0, 0.0, 0.0), slab.normal, 0.7 * near);
    k.occlusion = mix(1.0, 0.45 + 0.55 * ramp, ridge_near);
    s = lay(s, k, in_kerb);
  }
  if (!street && distance < 45.0) {
    let drift = smoothstep(0.45, 0.80, noise(in.world.xz * 0.045 + 13.0)) * mix(0.02, 0.16, smoothstep(half_width - 0.9, half_width + 1.5, a)) * step(half_width - 1.3, a);
    let leaf = fallen_leaves(in.world.xz, drift * (1.0 + foot * 3.0));
    let shown = leaf.a * smoothstep(45.0, 25.0, distance);
    s.albedo = mix(s.albedo, leaf.rgb, shown);
    s.roughness = mix(s.roughness, 0.7, shown);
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
