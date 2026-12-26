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
  let watered = f32(frame.hall.w > 2.0);
  return clamp(smoothstep(0.30, 0.86, broad) * 0.78 + (close - 0.5) * 0.55 + climate() * mix(0.62, -0.15, watered), 0.0, 1.0);
}

fn climate() -> f32 {
  return select(frame.hall.w, frame.hall.w - 4.0, frame.hall.w > 2.0);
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

fn wheel_marks(out: f32, s_along: f32) -> f32 {
  let place = s_along / 70.0;
  let cell = floor(place);
  let pick = hash21(vec2f(cell, 23.0));
  let run = fract(place) * 70.0;
  let long = 18.0 + 40.0 * fract(pick * 7.3);
  if (pick < 0.45 || out < 0.0 || run > long) { return 0.0; }
  let bow = sin(run / long * PI) * (1.0 + 2.6 * fract(pick * 13.7));
  let ends = smoothstep(0.0, 3.0, run) * (1.0 - smoothstep(long - 5.0, long, run));
  let rut = 1.0 - smoothstep(0.12, 0.26, abs(abs(out - bow) - 0.80));
  return rut * ends * smoothstep(0.20, 0.55, noise(vec2f(s_along * 0.9, out * 2.0)));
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
  let clump = noise(xz * 1.35 + 17.0) * 0.55 + noise(xz * 3.7 + 5.0) * 0.45;
  colour *= mix(1.0, mix(0.62, 1.34, smoothstep(0.30, 0.70, clump)), mix(0.55, 0.85, mown) * near);
  let clover = smoothstep(0.60, 0.72, noise(xz * 0.52 + 71.0)) * mown;
  colour = mix(colour, vec3f(0.030, 0.066, 0.018) * mix(0.8, 1.2, clump), clover * 0.55);
  s.albedo = colour;
  s.roughness = 0.88;
  s.translucency = 0.30;
  let earth = soil(xz, normal, near, 8);
  s = lay(s, earth, clamp(bare_soil(xz) * mix(0.75, 0.45, mown), 0.0, 1.0));
  if (frame.runoff.w < -0.25 && frame.runoff.w > -0.75) {
    let blown = smoothstep(0.50, 0.66, layered_noise(xz * 0.037 + 31.0) + (1.0 - normal.y) * 2.2 + (noise(xz * 0.9) - 0.5) * 0.16);
    let marram = smoothstep(0.52, 0.60, noise(xz * 1.7) * 0.6 + noise(xz * 0.45 + 8.0) * 0.4);
    s = lay(s, sand_surface(world, normal, near), blown * (1.0 - marram * 0.75) * (1.0 - mown));
  }
  if (floor_share > 0.0) {
    var litter = soil(xz * 0.8, normal, near, 8);
    litter.albedo *= vec3f(0.62, 0.58, 0.50) * mix(0.7, 1.2, noise(xz * 0.4));
    let undergrowth = mix(vec3f(0.005, 0.009, 0.004), vec3f(0.014, 0.021, 0.008), layered_noise(xz * 0.21));
    let fern = smoothstep(0.42, 0.62, layered_noise(xz * 0.63 + 5.0)) * 0.8;
    litter.albedo = mix(undergrowth, mix(litter.albedo * 0.22, undergrowth, fern), near);
    litter.occlusion = 0.35;
    litter.roughness = 1.0;
    s = lay(s, litter, smoothstep(0.25, 0.75, floor_share + (noise(xz * 0.35) - 0.5) * 0.5) * 0.97);
  }
  return s;
}

fn sand_surface(world: vec3f, normal: vec3f, near: f32) -> Surface {
  let xz = world.xz;
  let grain = untiled(xz * 0.55, 8, 0.23);
  let bend = layered_noise(xz * 0.05) * 9.0;
  let crest = sin(xz.x * 5.2 + xz.y * 2.1 + bend + noise(xz * 0.9) * 2.4);
  let drift = smoothstep(0.42, 0.62, layered_noise(xz * 0.021 + 14.0));
  let close = near * near;
  var s = plain_surface(perturb(normal, vec3f(1.0, 0.0, 0.0), normalize(grain.normal + vec3f(crest * 0.10 * drift, crest * 0.04 * drift, 0.0)), 1.0 * near));
  let speck = clamp(grey(grain.colour.rgb) / max(grey(mean_colour(8)), 1e-3), 0.4, 1.7);
  let pale = mix(vec3f(0.315, 0.232, 0.146), vec3f(0.395, 0.318, 0.222), layered_noise(xz * 0.013 + 3.0));
  s.albedo = pale * mix(vec3f(0.86, 0.80, 0.74), vec3f(1.05), drift) * mix(1.0, speck, mix(0.55, 0.18, drift) * mix(0.4, 1.0, near));
  s.albedo *= mix(1.0, 0.94 + crest * 0.06, drift * close);
  let pebble = smoothstep(0.80, 0.86, noise(xz * 6.3)) * (1.0 - drift) * close;
  s.albedo = mix(s.albedo, vec3f(0.17, 0.14, 0.11), pebble * 0.7);
  s.roughness = 0.95;
  return s;
}

fn desert(under: Surface, world: vec3f, n: vec3f, near: f32, mown: f32) -> Surface {
  let kept = mown * f32(frame.hall.w > 2.0);
  let share = smoothstep(0.5, 0.85, climate() + (layered_noise(world.xz * 0.12) - 0.5) * 0.12) * (1.0 - kept);
  if (share <= 0.0) { return under; }
  return lay(under, sand_surface(world, n, near), share);
}

fn farmland(under: Surface, world: vec3f, wood: f32) -> Surface {
  let share = smoothstep(160.0, 420.0, length(frame.eye.xyz - world)) * (1.0 - smoothstep(0.45, 0.7, climate())) * (1.0 - wood);
  if (share <= 0.0) { return under; }
  let bent = world.xz + (vec2f(noise(world.xz * 0.004), noise(world.zx * 0.004 + 9.0)) - 0.5) * 130.0;
  let turned = vec2f(bent.x * 0.94 + bent.y * 0.34, bent.y * 0.94 - bent.x * 0.34);
  let row = floor(turned.y / 170.0);
  let cell = vec2f(turned.x / 230.0 + hash21(vec2f(row, 3.0)), turned.y / 170.0);
  let id = floor(cell);
  let at = fract(cell);
  let kind = hash21(id + 17.0);
  let shade = hash21(id + 41.0);
  var crop = mix(vec3f(0.045, 0.068, 0.020), vec3f(0.080, 0.095, 0.032), shade);
  crop = mix(crop, mix(vec3f(0.20, 0.165, 0.075), vec3f(0.25, 0.21, 0.11), shade), step(0.62, kind));
  crop = mix(crop, mix(vec3f(0.105, 0.078, 0.052), vec3f(0.135, 0.105, 0.072), shade), step(0.86, kind));
  let along = select(turned.x, turned.y, shade > 0.5);
  crop *= mix(0.93, 1.07, layered_noise(vec2f(along * 0.35, id.x)));
  let wide = vec2f(3.2 / 230.0, 3.2 / 170.0);
  let rim = min(min(at.x, 1.0 - at.x) / wide.x, min(at.y, 1.0 - at.y) / wide.y);
  crop = mix(vec3f(0.020, 0.034, 0.012), crop, smoothstep(0.7, 1.4, rim));
  var s = under;
  s.albedo = mix(under.albedo, crop * mix(0.8, 1.15, layered_noise(world.xz * 0.02)), share * 0.85);
  return s;
}

fn suburb(under: Surface, world: vec3f, wood: f32) -> Surface {
  let distance = length(frame.eye.xyz - world);
  let share = smoothstep(700.0, 1300.0, distance) * (1.0 - wood);
  if (share <= 0.0) { return under; }
  let bent = world.xz + (vec2f(noise(world.xz * 0.0012), noise(world.zx * 0.0012 + 9.0)) - 0.5) * 260.0;
  let turned = vec2f(bent.x * 0.88 + bent.y * 0.47, bent.y * 0.88 - bent.x * 0.47);
  let block = vec2f(150.0, 74.0);
  let at = fract(turned / block) * block;
  let street = 1.0 - smoothstep(5.0, 8.0, min(min(at.x, block.x - at.x), min(at.y, block.y - at.y)));
  let plot = vec2f(17.0, 24.0);
  let id = floor(turned / plot);
  let inner = abs(fract(turned / plot) - 0.5);
  let pick = hash21(id + 5.0);
  let shade = hash21(id + 31.0);
  var roof = mix(vec3f(0.14, 0.135, 0.13), vec3f(0.36, 0.35, 0.33), shade);
  roof = mix(roof, vec3f(0.21, 0.10, 0.065), step(0.72, pick));
  let blur = smoothstep(500.0, 2600.0, distance);
  let built = mix(step(max(inner.x, inner.y), 0.36) * step(pick, 0.86), 0.45, blur);
  let green = mix(vec3f(0.026, 0.045, 0.016), vec3f(0.055, 0.078, 0.028), layered_noise(world.xz * 0.05));
  var town = mix(green, mix(roof, vec3f(0.22, 0.20, 0.18), blur), built);
  town = mix(town, vec3f(0.11, 0.11, 0.112), street * mix(1.0, 0.35, blur));
  let park = smoothstep(0.60, 0.68, noise(world.xz * 0.0021 + 40.0));
  town = mix(town, green, park);
  var s = under;
  s.albedo = mix(under.albedo, town, share);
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
  var s = plain_surface(perturb(normal, vec3f(1.0, 0.0, 0.0), slab.normal, 0.9 * near));
  let grain = grey(slab.colour.rgb) / max(grey(mean_colour(11)), 1e-3);
  let quarter = floor(world.xz / 46.0 + layered_noise(world.xz * 0.02) * 0.8);
  let tone = array<vec3f, 4>(vec3f(0.235, 0.215, 0.185), vec3f(0.215, 0.165, 0.135), vec3f(0.20, 0.195, 0.185), vec3f(0.255, 0.225, 0.175))[u32(hash21(quarter) * 3.99)];
  let stone = hash21(floor(world.xz / 0.6));
  s.albedo = tone * mix(0.84, 1.12, layered_noise(world.xz * 0.13)) * clamp(grain, 0.40, 1.5) * mix(1.0, mix(0.86, 1.10, stone), near);
  let joint = min(abs(fract(world.x / 0.6) - 0.5), abs(fract(world.z / 0.6) - 0.5));
  s.albedo *= mix(1.0, 0.62, (1.0 - smoothstep(0.004, 0.014, joint)) * near * near);
  let gum = smoothstep(0.80, 0.86, noise(world.xz * 5.3)) * 0.35 * near;
  let damp = smoothstep(0.52, 0.78, layered_noise(world.xz * 0.47)) * 0.38;
  s.albedo *= (1.0 - gum) * (1.0 - damp);
  s.roughness = mix(0.80, 0.62, damp);
  return s;
}

fn masonry(uv: vec2f) -> Sampled {
  return untiled(uv * 0.40, 13, 0.10);
}

fn bank_surface(world: vec3f, n: vec3f, near: f32) -> Surface {
  let side = smoothstep(0.42, 0.58, abs(n.x) / max(abs(n.x) + abs(n.z), 1e-3));
  let a = masonry(world.xy + vec2f(0.0, world.z * 0.02));
  let b = masonry(world.zy + vec2f(3.7, world.x * 0.02));
  let rock = mix(a.colour.rgb, b.colour.rgb, side);
  let along = mix(world.x, world.z, side);
  let level = world.y / 3.6 + layered_noise(vec2f(along * 0.012, 4.0)) * 0.8;
  let up = fract(level) * 3.6;
  let wall = smoothstep(0.90, 0.80, n.y);
  var s = plain_surface(perturb(n, vec3f(0.0, 1.0, 0.0), mix(a.normal, b.normal, side), 1.3 * near));
  let grain = clamp(grey(rock) / max(grey(mean_colour(13)), 1e-3), 0.25, 1.7);
  let weather = layered_noise(vec2f(along * 0.35, world.y * 0.10));
  s.albedo = mix(vec3f(0.215, 0.185, 0.145), vec3f(0.275, 0.25, 0.21), layered_noise(vec2f(along, world.y) * 0.09)) * grain;
  s.albedo *= mix(0.55, 1.08, smoothstep(0.25, 0.60, weather));
  s.occlusion = clamp(0.35 + grain * 0.65, 0.4, 1.0);
  s.roughness = 0.90;
  let pw = fwidth(world.y);
  let coping = band(up, 0.0, 0.30, pw);
  s.albedo = mix(s.albedo, vec3f(0.36, 0.335, 0.29) * mix(0.7, 1.05, weather), coping * wall);
  let leafy = noise(vec2f(along, world.y) * 9.0) * 0.6 + noise(vec2f(along, world.y) * 21.0) * 0.4;
  let hang = layered_noise(vec2f(along * 0.22, 9.0)) * 3.4 - 0.7;
  let below = 3.6 - up;
  let ivy = smoothstep(-0.25, 0.25, hang - below + (leafy - 0.5) * 0.9) + smoothstep(0.56, 0.66, layered_noise(vec2f(along, world.y) * 0.13) + (leafy - 0.5) * 0.16);
  let planted = max(1.0 - wall, clamp(ivy, 0.0, 1.0));
  if (planted > 0.0) {
    var green = plain_surface(normalize(n + (vec3f(leafy, noise(world.xz * 13.0 + world.y), noise(world.zx * 11.0)) - 0.5) * 1.1 * near));
    let bloom = smoothstep(0.62, 0.70, layered_noise(vec2f(along, world.y) * 0.21 + 30.0)) * smoothstep(0.45, 0.60, leafy);
    green.albedo = mix(vec3f(0.020, 0.036, 0.012), vec3f(0.072, 0.098, 0.030), leafy) * mix(0.75, 1.2, noise(world.xz * 0.5));
    green.albedo = mix(green.albedo, vec3f(0.30, 0.030, 0.13), bloom * 0.75);
    green.roughness = 0.75;
    green.translucency = 0.25;
    green.occlusion = mix(0.45, 1.0, leafy);
    s = lay(s, green, planted);
  }
  return s;
}

fn footway(world: vec3f, n: vec3f, near: f32) -> Surface {
  var s = paving_surface(world, n, near);
  let bank = smoothstep(0.965, 0.945, n.y + (noise(world.xz * 0.8) - 0.5) * 0.012);
  if (bank > 0.0) { s = lay(s, bank_surface(world, n, near), bank); }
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
  let green = grass_surface(in.world, n, near, 0.0, vec2f(1000.0, 0.0), 0.25);
  let wooded = smoothstep(0.35, 0.65, in.edge.x + (noise(in.world.xz * 0.5) - 0.5) * 0.3);
  s = lay(s, green, wooded);
  let bank = smoothstep(0.965, 0.945, n.y + (noise(in.world.xz * 0.8) - 0.5) * 0.012);
  if (bank > 0.0) { s = lay(s, bank_surface(in.world, n, near), bank); }
  let distant = smoothstep(500.0, 1400.0, length(frame.eye.xyz - in.world));
  if (distant > 0.0) {
    let trees = layered_noise(in.world.xz * 0.035);
    let bare = max(smoothstep(0.48, 0.72, trees + (0.8 - n.y) * 0.5), smoothstep(0.3, 0.9, climate()));
    let hill = mix(vec3f(0.030, 0.046, 0.020), mix(vec3f(0.17, 0.155, 0.115), vec3f(0.24, 0.185, 0.125), clamp(climate(), 0.0, 1.0)), bare);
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

fn paint_left(uv: vec2f, grain: f32, rubbed: f32, near: f32) -> f32 {
  let age = layered_noise(uv * vec2f(0.55, 0.16));
  let speck = noise(uv * vec2f(17.0, 9.0)) * 0.30 + noise(uv * vec2f(46.0, 31.0)) * 0.24 + noise(uv * vec2f(5.1, 1.7)) * 0.16 + clamp(grain, 0.4, 1.6) * 0.22;
  let bare = mix(0.20, 0.50, smoothstep(0.30, 0.80, age)) + rubbed * 0.22;
  let soft = mix(0.16, 0.05, near);
  return smoothstep(bare - soft, bare + soft, speck);
}

struct Palette {
  first: vec3f,
  behind: vec3f,
  striped: bool,
}

fn kerb_palette() -> Palette {
  let red = vec3f(0.43, 0.030, 0.020);
  switch i32(frame.runoff.z + 0.5) {
    case 1: { return Palette(red, vec3f(0.022, 0.088, 0.036), false); }
    case 2: { return Palette(vec3f(0.030, 0.105, 0.36), vec3f(0.030, 0.105, 0.36), true); }
    case 3: { return Palette(red, vec3f(0.030, 0.062, 0.24), true); }
    default: { return Palette(red, vec3f(0.022, 0.088, 0.036), false); }
  }
}

fn second_tint(s_along: f32) -> vec3f {
  let white = vec3f(0.62, 0.60, 0.56);
  let turn = fract(floor(s_along / 2.4) * 0.5) > 0.25;
  switch i32(frame.runoff.z + 0.5) {
    case 1: { return vec3f(0.66, 0.43, 0.035); }
    case 3: { return select(white, vec3f(0.040, 0.080, 0.30), turn); }
    case 4: { return select(white, vec3f(0.030, 0.20, 0.065), turn); }
    default: { return white; }
  }
}

fn coated(a: f32, s_along: f32, kerb_edge: f32, barrier: f32, street: bool, pw: f32) -> f32 {
  let first = select(kerb_edge + 2.6, kerb_edge - 0.9, street);
  return band(a, first, barrier - select(2.2, 0.5, street), pw + 0.02);
}

fn coat_colour(a: f32, s_along: f32, width: f32) -> vec3f {
  switch i32(frame.runoff.y + 0.5) {
    case 2: {
      let place = fract((a - s_along * 0.16) / 9.0) * 3.0;
      let soft = clamp(width * 0.33, 0.004, 0.5);
      let red = vec3f(0.29, 0.026, 0.024);
      let white = vec3f(0.50, 0.50, 0.48);
      let blue = vec3f(0.024, 0.045, 0.145);
      let near = mix(mix(blue, white, smoothstep(1.4 - soft, 1.4 + soft, place)), red, smoothstep(1.7 - soft, 1.7 + soft, place));
      return mix(near, blue, smoothstep(3.0 - soft, 3.0, place));
    }
    case 3: { return vec3f(0.045, 0.245, 0.260); }
    case 4: { return vec3f(0.026, 0.098, 0.046); }
    default: { return vec3f(0.024, 0.070, 0.205); }
  }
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
  if (a > 2500.0) {
    let water = water_surface(in.world, 0.0);
    return vec4f(haze(shade(water, in.world, in.clip.xy), in.world), 1.0);
  }
  let mown = (1.0 - smoothstep(barrier - 0.5, barrier + 0.5, a)) * step(a, 100.0);
  let wild = !street && a > 60.0;
  var s = grass_surface(in.world, n, near, mown, vec2f(d, s_along), select(0.0, in.edge.x, wild));
  if (street) { s = footway(in.world, n, near); } else { s = desert(s, in.world, n, near, mown); }
  if (wild) {
    let urban = frame.runoff.w > 0.1 && frame.runoff.w < 0.5;
    if (urban) { s = suburb(s, in.world, in.edge.x); } else { s = farmland(s, in.world, in.edge.x); }
    return vec4f(haze(shade(s, in.world, in.clip.xy), in.world), 1.0);
  }
  let travel = along_track(in.world, s_along);
  let uv = vec2f(d, s_along);
  let gravel = untiled(in.world.xz * 0.55, 2, 0.3);
  let worn = track_wear(d, s_along);

  let frayed = (noise(in.world.xz * 2.3) - 0.5) * 0.22 + (noise(in.world.xz * 9.0) - 0.5) * 0.10;
  let is_road = 1.0 - smoothstep(half_width - pw, half_width + pw, a);
  let paved_runoff = smoothstep(0.30, 0.40, runoff + (noise(in.world.xz * 0.8) - 0.5) * 0.06);
  let all_paved = frame.runoff.x > 0.5;
  let runoff_limit = select(14.0 + (noise(vec2f(s_along * 0.05, 2.0)) - 0.5) * 0.4, max(barrier - 1.1, 14.0), all_paved);
  let street_side = select(0.0, 1.0 - smoothstep(barrier + 0.3 - pw, barrier + 0.3 + pw, a), street);
  let in_asphalt = max(max(paved_runoff * (1.0 - smoothstep(runoff_limit - pw, runoff_limit + pw, a)), step(0.5, pit)), street_side);
  let ragged = (layered_noise(in.world.xz * 1.6) - 0.5) * 1.1;
  let in_gravel = select(1.0, 0.0, street || all_paved) * paved_runoff * smoothstep(runoff_limit - pw, runoff_limit + pw, a) * (1.0 - smoothstep(barrier - 1.4, barrier - 1.1, a + ragged));
  let in_kerb = smoothstep(half_width - pw, half_width + pw, a) * (1.0 - smoothstep(kerb_edge - pw, kerb_edge + pw, a)) * smoothstep(0.02, 0.06, kerb);

  let beyond = a - barrier;
  let outer_edge = select(half_width, kerb_edge, kerb > 0.05);
  let verge = 1.0 - smoothstep(0.05, 0.75, a - outer_edge + frayed * 1.6);
  let foot = exp(-abs(beyond) * 3.2) * 0.55;
  let service = band(beyond + frayed * 2.4, 1.3, 4.1, 0.35) * (1.0 - step(0.5, pit));
  let rutted = wheel_marks(a - outer_edge, s_along + select(0.0, 3500.0, d > 0.0)) * step(a, barrier - 0.6);
  let ridden = max(max(verge * 0.92, rutted * 0.85), clamp(worn.x * 1.6 + worn.y * 0.8, 0.0, 1.0) * step(a, barrier));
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
    let drift = noise(vec2f(s_along * 0.035, 7.0)) * 2.6 + noise(in.world.xz * 0.45) * 0.55 + noise(in.world.xz * 1.9) * 0.16;
    let combed = smoothstep(0.30, 0.62, noise(in.world.xz * 0.085 + 3.0)) * smoothstep(0.18, 0.55, noise(in.world.xz * 0.7 + 40.0));
    let rake = mix(0.5, sin((a + drift) * mix(6.0, 10.5, noise(vec2f(s_along * 0.012, 21.0)))) * 0.5 + 0.5, combed);
    let stones = grey(gravel.colour.rgb) / max(grey(mean_colour(2)), 1e-3) * mix(1.0, grey(coarse.colour.rgb) / max(grey(mean_colour(2)), 1e-3), 0.5);
    g.albedo = vec3f(0.330, 0.275, 0.198) * clamp(stones, 0.30, 1.75) * mix(0.90, 1.05, rake * near);
    g.albedo *= mix(0.80, 1.10, layered_noise(in.world.xz * 0.21));
    let ploughed = smoothstep(0.62, 0.70, noise(vec2f(d * 0.55 - s_along * 0.10, s_along * 0.018 + 5.0)));
    g.albedo *= 1.0 - 0.28 * ploughed;
    g.roughness = 0.94;
    g.occlusion = mix(1.0, clamp(0.35 + stones * 0.6, 0.3, 1.0), near);
    s = lay(s, g, in_gravel);
  }

  let paved = max(is_road, in_asphalt);
  if (paved > 0.0) {
    var r = road_surface(in.world, n, uv, worn, is_road, pit * (1.0 + step(barrier, pit_wall() + 0.5)), near, vec2f(pw, length_width));
    let painted = band(a, kerb_edge + 0.35, kerb_edge + 1.75, pw) * in_asphalt * step(0.05, kerb) * (1.0 - step(0.5, pit)) * select(1.0, 0.0, street);
    let chipped = paint_left(uv + 31.0, 1.0, worn.x, near);
    let slant = segment_mask(s_along + a * 1.0, 3.2, 0.5, max(length_width + pw, 0.004));
    let palette = kerb_palette();
    let tint = mix(palette.behind, select(palette.behind * 0.9, vec3f(0.52, 0.52, 0.50), palette.striped), slant);
    r.albedo = mix(r.albedo, tint * mix(0.75, 1.05, layered_noise(uv * 1.7)), painted * chipped * 0.92);
    r.roughness = mix(r.roughness, 0.55, painted * chipped);
    let coat = select(1.0, 0.0, frame.runoff.y < 0.5) * in_asphalt * (1.0 - step(0.5, pit)) * coated(a, s_along, kerb_edge, barrier, street, pw);
    if (coat > 0.0) {
      let shine = grey(r.albedo) / 0.10;
      let bare = paint_left(uv + 77.0, shine, worn.x, near);
      let fresh = coat_colour(a, s_along, pw + 0.16 * length_width) * clamp(shine, 0.6, 1.5) * mix(0.78, 1.06, layered_noise(uv * 0.13));
      r.albedo = mix(r.albedo, fresh, coat * mix(0.45, 0.94, bare));
      r.roughness = mix(r.roughness, 0.62, coat * bare);
    }
    s = lay(s, r, paved);
    let grit = select(1.0, 0.0, street || all_paved) * (1.0 - is_road) * smoothstep(runoff_limit - 1.6, runoff_limit, a) * step(pit, 0.5);
    if (grit > 0.01 && pw < 0.03) {
      let loose = chips(in.world.xz, 0.032, 17.0);
      let thrown = step(1.0 - 0.34 * grit * grit, loose.tone) * smoothstep(0.14, 0.26, loose.gap) * (1.0 - smoothstep(0.008, 0.03, pw));
      let hue = fract(loose.tone * 57.0);
      s.albedo = mix(s.albedo, mix(vec3f(0.17, 0.145, 0.115), vec3f(0.36, 0.31, 0.235), hue) * mix(0.72, 1.12, loose.lean.y + 0.5), thrown);
    }
    s.albedo = mix(s.albedo, vec3f(0.150, 0.130, 0.100), grit * 0.22 * noise(in.world.xz * 3.0));
  }

  let apron = select(1.0, 0.0, street) * band(a, kerb_edge, kerb_edge + 1.35 + frayed * 0.25, pw) * step(0.05, kerb) * (1.0 - in_asphalt) * (1.0 - in_gravel);
  if (apron > 0.0) {
    let slab = untiled(uv * 0.55, 14, 0.2);
    let grain = grey(slab.colour.rgb) / max(grey(mean_colour(14)), 1e-3);
    var c = plain_surface(perturb(n, vec3f(1.0, 0.0, 0.0), slab.normal, 0.9 * near));
    let chipped = paint_left(uv, grain, worn.x, near);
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
    let chips = 1.0 - paint_left(uv * 1.3 + 11.0, grain, worn.x * 0.5 - 0.25, near);
    let period = fract(s_along / 0.30);
    let ridge_near = exp(-length_width * 14.0);
    let ramp = smoothstep(0.0, 0.72, period) * (1.0 - smoothstep(0.80, 1.0, period));
    let crest = smoothstep(0.55, 0.78, period) * (1.0 - smoothstep(0.80, 0.92, period));
    let faded = mix(second_tint(s_along), kerb_palette().first, filtered);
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
  var clear = 1.0;
  if (frame.weather.x > 0.01) {
    s = soaked(s, in.world, n, paved * (1.0 - in_kerb * 0.3), worn.x * is_road, a / half_width, pw, select(uv, in.world.xz * vec2f(1.0, 1.0), street && a > barrier));
    let nv = clamp(dot(s.coat_normal, normalize(frame.eye.xyz - in.world)), 0.0, 1.0);
    clear = 1.0 - s.coat * (0.04 + 0.96 * pow(clamp(1.0 - nv, 0.0, 1.0), 5.0)) * paved;
  }
  return vec4f(haze(shade(s, in.world, in.clip.xy), in.world), clear);
}

fn drops(p: vec2f, time: f32) -> vec2f {
  var lean = vec2f(0.0);
  for (var k = 0; k < 2; k++) {
    let q = p * (5.0 + f32(k) * 2.3) + f32(k) * 17.0;
    let cell = floor(q);
    let beat = time * 1.7 + hash21(cell + 3.0) * 7.0;
    let place = hash22(cell + floor(beat) * 1.7) * 0.5 + 0.25;
    let away = fract(q) - place;
    let far = length(away);
    let ring = far - fract(beat) * 0.30;
    lean += away / max(far, 1e-3) * sin(ring * 60.0) * exp(-abs(ring) * 26.0) * (1.0 - fract(beat));
  }
  return lean;
}

fn soaked(dry: Surface, world: vec3f, n: vec3f, paved: f32, line: f32, side: f32, pw: f32, uv: vec2f) -> Surface {
  var s = dry;
  let water = frame.weather.x;
  let level = layered_noise(uv * vec2f(0.42, 0.075) + 3.0) * 0.58 + layered_noise(uv * vec2f(1.15, 0.34) + 21.0) * 0.42;
  let drying = smoothstep(0.02, 0.10, water - frame.weather.y);
  let film = clamp(water * 3.4 - line * drying * 1.5 - (level - 0.5) * 0.9 * (1.0 - smoothstep(0.10, 0.45, water)), 0.0, 1.0);
  let brink = 0.70 - water * 0.24 - smoothstep(0.55, 1.05, side) * 0.07 + line * 0.05;
  let soft = 0.06 + min(pw * 0.8, 0.12);
  let pool = smoothstep(brink - soft * 0.5, brink + soft, level + (noise(world.xz * 5.0) - 0.5) * 0.05) * smoothstep(0.12, 0.40, water) * paved;
  s.albedo *= mix(1.0, mix(0.62, 0.27, paved), film);
  s.albedo *= mix(1.0, 0.70, pool);
  s.metallic *= 1.0 - film * 0.9;
  s.roughness = mix(s.roughness, mix(0.66, 0.62, paved), film);
  let grain = heading(s.normal - n * 0.0, n);
  var skin = normalize(mix(n, grain, mix(0.30, 0.0, pool)));
  if (frame.weather.y > 0.02 && pw < 0.03) {
    let ring = drops(world.xz, frame.options.z) * frame.weather.y * (1.0 - smoothstep(0.010, 0.030, pw));
    skin = normalize(skin + vec3f(ring.x, 0.0, ring.y) * mix(0.02, 0.07, pool));
  }
  s.coat_normal = skin;
  let graze = clamp(dot(n, normalize(frame.eye.xyz - world)), 0.0, 1.0);
  let ruffled = max(graze, mix(0.13, 0.045, pool));
  let kept = (0.04 + 0.96 * pow(clamp(1.0 - ruffled, 0.0, 1.0), 5.0)) / (0.04 + 0.96 * pow(clamp(1.0 - graze, 0.0, 1.0), 5.0));
  s.coat = film * mix(0.10, mix(mix(0.42, 0.95, smoothstep(0.30, 0.05, graze)), 1.0, pool), paved) * kept;
  s.normal = normalize(mix(s.normal, n, film * 0.45 + pool * 0.4));
  return s;
}

fn along_track(world: vec3f, value: f32) -> vec3f {
  let gx = dpdx(value);
  let gy = dpdy(value);
  let direction = dpdx(world) * gx + dpdy(world) * gy;
  return direction / max(length(direction), 1e-6);
}
