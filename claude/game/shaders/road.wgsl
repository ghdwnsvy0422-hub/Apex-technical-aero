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

fn broad(uv: vec2f, layer: i32) -> f32 {
  let size = f32(textureDimensions(surface_colour).x);
  let level = max(log2(max(length(dpdx(uv)), length(dpdy(uv))) * size), log2(size) - 5.0);
  return grey(textureSampleLevel(surface_colour, tiled, uv, layer, level).rgb) / grey(mean_colour(layer));
}

fn mean_colour(layer: i32) -> vec3f {
  return textureSampleLevel(surface_colour, tiled, vec2f(0.5), layer, 11.0).rgb;
}

fn grey(c: vec3f) -> f32 {
  return dot(c, vec3f(0.3333));
}

fn track_wear(d: f32, s: f32) -> vec2f {
  let span = frame.marks.y;
  let layer = clamp(floor(s / span), 0.0, frame.marks.x - 1.0);
  let scale = vec2f(0.5 / frame.marks.z, 1984.0 / 2048.0 / span);
  let uv = vec2f(d * scale.x + 0.5, (s - layer * span) * scale.y + 32.0 / 2048.0);
  let dx = vec2f(dpdx(d), dpdx(s)) * scale;
  let dy = vec2f(dpdy(d), dpdy(s)) * scale;
  let inside = 1.0 - smoothstep(frame.marks.z - 1.0, frame.marks.z, abs(d));
  return textureSampleGrad(track_marks, clamped, uv, i32(layer), dx, dy).rg * inside;
}

struct Repair {
  shade: f32,
  fresh: f32,
  seal: f32,
}

fn repairs(uv: vec2f, pw: vec2f) -> Repair {
  var out = Repair(1.0, 0.0, 0.0);
  let cell_length = 38.0;
  let cell = floor(uv.y / cell_length);
  for (var k = 0.0; k < 2.0; k += 1.0) {
    let pick = hash22(vec2f(cell * 7.0 + k, 11.0 + k * 5.0));
    if (pick.x > frame.tarmac[1].x) { continue; }
    let size = hash22(vec2f(cell + 31.0, k + 3.0));
    let long = mix(2.5, 19.0, size.x * size.x);
    let wide = mix(0.9, 3.7, size.y);
    let start = vec2f(mix(-7.0, 7.0 - wide, pick.y), cell * cell_length + 3.0 + hash21(vec2f(cell, k + 40.0)) * (cell_length - long - 6.0));
    let ragged = (noise(uv * 3.0) - 0.5) * 0.03;
    let far = abs(uv - start - vec2f(wide, long) * 0.5) - vec2f(wide, long) * 0.5 + ragged;
    let edge = max(far.x, far.y);
    let soft = max(pw.x, pw.y);
    let inside = 1.0 - smoothstep(-soft, soft, edge);
    let tone = mix(0.52, 1.20, hash21(vec2f(cell, k + 9.0)));
    out.shade = mix(out.shade, tone, inside);
    out.fresh = max(out.fresh, inside);
    out.seal = max(out.seal, (1.0 - smoothstep(0.022, 0.034 + soft, abs(edge))) * 0.04 / (0.04 + soft));
  }
  return out;
}

fn cracks(uv: vec2f, pw: vec2f) -> vec2f {
  let soft = max(pw.x, pw.y);
  let strip = 5.3;
  let part = 34.0;
  let id = vec2f(floor(uv.x / strip), floor(uv.y / part));
  let pick = hash22(id * 3.0 + 61.0);
  let place = hash22(id * 5.0 + 17.0);
  let along = fract(uv.y / part);
  let wander = (noise(vec2f(uv.y * 0.35, id.x * 9.0)) - 0.5) * 0.9 + (noise(vec2f(uv.y * 2.1, id.x * 7.0 + 3.0)) - 0.5) * 0.16;
  let off = abs(uv.x - (id.x + mix(0.3, 0.7, place.x)) * strip - wander);
  let ends = smoothstep(0.04, 0.10, along - place.y * 0.4) * (1.0 - smoothstep(0.0, 0.10, along - place.y * 0.4 - mix(0.2, 0.5, pick.y)));
  let width = 0.026 + 0.016 * noise(uv * vec2f(1.0, 3.0));
  let sealed = (1.0 - smoothstep(width, width + 0.010 + pw.x, off)) * width / (width + pw.x) * step(pick.x, frame.tarmac[1].x * 0.72) * smoothstep(0.0, 0.3, ends);
  let gap = 11.0;
  let line = floor(uv.y / gap);
  let chance = hash22(vec2f(line, 83.0));
  let centre = mix(-frame.blob.x, frame.blob.x, chance.y);
  let across = (line + 0.5) * gap + (noise(vec2f(uv.x * 0.9, line)) - 0.5) * 1.3 + (noise(vec2f(uv.x * 6.0, line + 5.0)) - 0.5) * 0.22;
  let reach = 1.0 - smoothstep(1.2, 2.2, abs(uv.x - centre));
  let open = (1.0 - smoothstep(0.003, 0.008 + pw.y, abs(uv.y - across))) * 0.012 / (0.012 + pw.y) * reach * step(chance.x, 0.16) * exp(-soft * 6.0);
  return vec2f(sealed, open);
}

struct Chips {
  tone: f32,
  gap: f32,
  lean: vec2f,
}

fn chips(uv: vec2f, size: f32, seed: f32) -> Chips {
  let q = uv / size;
  let home = floor(q);
  let inside = fract(q);
  var best = vec3f(9.0, 0.0, 0.0);
  var second = 9.0;
  var stone = home;
  for (var y = -1.0; y < 1.5; y += 1.0) {
    for (var x = -1.0; x < 1.5; x += 1.0) {
      let cell = vec2f(x, y);
      let to = cell + hash22(home + cell + seed) * 0.8 + 0.1 - inside;
      let far = dot(to, to);
      if (far < best.x) {
        second = best.x;
        best = vec3f(far, to);
        stone = home + cell;
      } else if (far < second) {
        second = far;
      }
    }
  }
  return Chips(hash21(stone * 1.31 + seed), sqrt(second) - sqrt(best.x), -best.yz);
}

fn spots(uv: vec2f, cell: f32, share: f32, seed: f32) -> f32 {
  let q = uv / cell;
  let id = floor(q);
  let pick = hash22(id + seed);
  if (pick.x > share) { return 0.0; }
  let place = fract(q) - mix(vec2f(0.3), vec2f(0.7), hash22(id * 1.7 + seed));
  return (1.0 - smoothstep(0.10, 0.28, length(place) + (noise(uv * 30.0) - 0.5) * 0.12)) * (0.4 + 0.6 * pick.y);
}

fn speckle(uv: vec2f, pw: vec2f) -> f32 {
  let wide = 0.016 * exp2(ceil(max(log2(pw.x * 1.3 / 0.016), 0.0)));
  let level = max(log2(pw.y * 1.3 / 0.016), 0.0);
  let long = 0.016 * exp2(floor(level));
  let close = noise(uv / vec2f(wide, long) + 13.0);
  let far = noise(uv / vec2f(wide, long * 2.0) + 13.0);
  let spread = inverseSqrt(1.0 + pow(wide * long / 0.000256, 0.62));
  return (mix(close, far, fract(level)) - 0.5) * spread * 1.414;
}

fn crumbs(uv: vec2f, soft: f32, share: f32) -> f32 {
  let q = uv / vec2f(0.105, 0.150);
  let id = floor(q);
  let pick = hash22(id + 71.0);
  if (pick.x > share) { return 0.0; }
  let place = (fract(q) - mix(vec2f(0.25), vec2f(0.75), hash22(id * 1.9 + 23.0))) * vec2f(0.105, 0.150);
  let turn = pick.y * 6.283;
  let along = vec2f(cos(turn), sin(turn));
  let far = length(vec2f(dot(place, along) * 0.45, dot(place, vec2f(-along.y, along.x))));
  let size = mix(0.004, 0.011, hash21(id + 5.0));
  return (1.0 - smoothstep(size, size + 0.004 + soft * 0.7, far)) * size / (size + soft * 0.35);
}

fn pit_wall() -> f32 {
  return frame.blob.x + select(3.7, 2.4, frame.marks.w > 0.5);
}

fn painted_lines(uv: vec2f, is_road: f32, pit: f32, pw: vec2f) -> f32 {
  let d = uv.x;
  let a = abs(d);
  let half_width = frame.blob.x;
  var paint = band(a, half_width - 0.20, half_width - 0.05, pw.x) * is_road;
  let start = uv.y - 4.0;
  paint = max(paint, band(start, -0.25, 0.25, pw.y) * is_road * step(a, half_width - 0.2));
  let behind = frame.blob.w - uv.y - frame.grid.x;
  let row = floor((behind + 1.2) / frame.grid.y);
  let from_line = behind - row * frame.grid.y;
  let on_grid = step(0.0, row) * step(row, 21.5) * is_road;
  let from_middle = d - select(-frame.grid.z, frame.grid.z, fract(row * 0.5) > 0.25);
  let aside = abs(from_middle);
  let box_width = frame.grid.w;
  paint = max(paint, on_grid * band(from_line, 0.0, 0.15, pw.y) * (1.0 - smoothstep(box_width - pw.x, box_width + pw.x, aside)));
  paint = max(paint, on_grid * band(aside, box_width - 0.12, box_width, pw.x) * band(from_line, 0.0, 1.3, pw.y));
  paint = max(paint, on_grid * band(aside, -0.04, 0.04, pw.x) * band(from_line, -1.1, 0.0, pw.y));
  if (pit > 1.5) {
    let wall = pit_wall();
    paint = max(paint, band(a, wall + 4.60, wall + 4.75, pw.x));
    paint = max(paint, band(a, wall + 12.00, wall + 12.15, pw.x));
  }
  return paint;
}

fn road_surface(world: vec3f, n: vec3f, uv: vec2f, worn: vec2f, is_road: f32, pit: f32, near: f32, pw: vec2f) -> Surface {
  var s = plain_surface(n);
  let soft = max(pw.x, pw.y);
  let stretch = hash21(vec2f(floor(uv.y / 260.0), 4.0));
  let old = clamp(step(1.0 - frame.tarmac[0].w, stretch) * 0.45 + (1.0 - is_road), 0.0, 1.0);
  let base_layer = select(0, 4, old > 0.5);
  let stone = untiled(uv * 1.35, base_layer, 0.08);
  let grain = grey(stone.colour.rgb) / max(grey(mean_colour(base_layer)), 1e-3);
  let macro_uv = uv / 30.0;
  let wide = broad(macro_uv, 6);
  let turned = mat2x2f(0.8, 0.6, -0.6, 0.8) * uv / 11.0;
  let middle = broad(turned, 6);
  let paver = floor((uv.x + frame.blob.x) / 3.75);
  let lane_tone = hash21(vec2f(paver, floor(uv.y / 260.0) + 50.0));
  let fix = repairs(uv, pw);

  let laid = frame.tarmac[0];
  let uneven = frame.tarmac[1].y;
  let rocky = 0.55 + 0.9 * laid.z;
  var base = mix(0.056, 0.083, old) * mix(laid.x, 1.0, 1.0 - is_road) * mix(0.88, 1.12, lane_tone) * fix.shade;
  base *= pow(max(wide, 0.05), 1.35 * uneven) * mix(1.0, middle, 0.85 * uneven);
  let blotch = noise(uv * vec2f(1.7, 0.6) + 11.0) * 0.6 + noise(uv * vec2f(4.3, 2.1) + 5.0) * 0.4;
  base *= mix(1.0, mix(1.0 - 0.30 * uneven, 1.0 + 0.30 * uneven, blotch), 1.0 - smoothstep(0.12, 0.60, soft));
  base *= mix(0.86, 1.14, layered_noise(vec2f(uv.x * 0.6, uv.y * 0.09)));
  let streak = noise(vec2f(uv.x * 3.1, uv.y * 0.021)) * 0.55 + noise(vec2f(uv.x * 8.7 + 4.0, uv.y * 0.047)) * 0.45;
  base *= mix(1.0, mix(0.74, 1.22, streak), 1.0 - smoothstep(0.10, 0.45, pw.x));
  var colour = mix(vec3f(1.0, 0.978, 0.945), select(vec3f(0.95, 0.985, 1.03), vec3f(1.07, 0.985, 0.87), laid.y > 0.0), abs(laid.y)) * base * clamp(mix(1.0, grain, 0.58 * near + 0.06), 0.50, 1.40);
  var fine = Chips(0.5, 0.3, vec2f(0.0));
  var coarse = fine;
  if (soft < 0.011) { fine = chips(uv, 0.0095, 5.0); }
  if (soft < 0.030) { coarse = chips(uv + 0.37, 0.021, 9.0); }
  let fine_seen = 1.0 - smoothstep(0.002, 0.011, soft);
  let coarse_seen = 1.0 - smoothstep(0.005, 0.030, soft);
  let pebble = mix(0.74, 1.04, smoothstep(0.02, 0.22, fine.gap)) * mix(0.82, 1.32, fine.tone * fine.tone);
  let gravel = mix(0.91, 1.20, coarse.tone * coarse.tone * coarse.tone) * mix(0.93, 1.01, smoothstep(0.0, 0.14, coarse.gap));
  colour *= mix(1.0, pebble, clamp(fine_seen * 0.85 * rocky, 0.0, 1.2)) * mix(1.0, gravel, clamp(coarse_seen * 0.80 * rocky, 0.0, 1.2));
  colour *= mix(vec3f(1.0), mix(vec3f(0.96, 0.99, 1.04), vec3f(1.06, 1.0, 0.93), hash21(vec2f(coarse.tone * 91.0, 3.0))), coarse_seen);
  let mottle = noise(uv * vec2f(11.0, 7.0)) * 0.5 + noise(uv * vec2f(27.0, 19.0)) * 0.5;
  colour *= mix(1.0, mix(0.87, 1.13, mottle), 1.0 - smoothstep(0.04, 0.20, soft));
  if (soft < 0.9) {
    colour *= 1.0 + speckle(uv, pw) * 0.82 * rocky * (1.0 - smoothstep(0.35, 0.9, soft));
  }
  var rough = mix(0.78, 0.93, stone.colour.a);
  var relief = 0.62;

  let lateral = abs(fract((uv.x + frame.blob.x) / 3.75 + 0.5) - 0.5) * 3.75 + (noise(vec2f(uv.y * 0.7, paver)) - 0.5) * 0.03;
  let joint = abs(fract(uv.y / 260.0 + 0.5) - 0.5) * 260.0;
  let seam = max((1.0 - smoothstep(0.006, 0.016 + pw.x, lateral)) * 0.012 / (0.012 + pw.x), (1.0 - smoothstep(0.02, 0.04 + pw.y, joint)) * 0.05 / (0.05 + pw.y)) * is_road;
  let broken = cracks(uv, pw);
  let tar = clamp(max(fix.seal, broken.x * (1.0 - fix.fresh)) + seam * 0.8, 0.0, 1.0);
  colour = mix(colour, vec3f(0.013, 0.013, 0.014), tar * 0.78);
  rough = mix(rough, 0.62, tar);
  relief = mix(relief, 0.25, tar);
  colour *= 1.0 - broken.y * 0.75 * (1.0 - fix.fresh);

  let drip = max(spots(uv, 0.55, 0.05, 3.0), spots(uv + 7.0, 1.9, 0.05, 8.0)) * exp(-soft * 5.0) * is_road;
  colour *= 1.0 - drip * 0.55;
  rough = mix(rough, 0.45, drip * 0.6);

  let paint_wear = smoothstep(0.30, 0.62, layered_noise(uv * vec2f(5.0, 2.4)) * 0.55 + grain * 0.32 - worn.x * 0.18);
  let paint = painted_lines(uv, is_road, pit, pw) * mix(mix(0.80, 1.0, paint_wear), paint_wear, near) * 0.96;
  colour = mix(colour, vec3f(0.60, 0.595, 0.575) * mix(0.86, 1.06, clamp(grain * 0.5, 0.0, 1.0)) * mix(0.80, 1.05, layered_noise(uv * vec2f(1.2, 0.35))), paint);
  rough = mix(rough, 0.50, paint);
  relief = mix(relief, 0.7, paint);

  let rubbed = worn.x * mix(0.72, 1.30, streak) * mix(1.0, 0.80 + 0.35 * fine.tone, fine_seen);
  let gripping = clamp(rubbed * 1.75 * mix(1.0, 0.70 + 0.4 * grain, near), 0.0, 0.86) * (1.0 - paint * 0.72);
  colour *= mix(1.0, mix(1.20, 0.92, smoothstep(0.02, 0.22, worn.x)), is_road * (1.0 - paint));
  colour = mix(colour, vec3f(0.0170, 0.0166, 0.0170) * mix(1.0, grain, 0.45 * near), gripping * 0.86);
  rough = mix(rough, mix(0.70, 0.40, after_dark()), gripping * 0.85);
  relief *= 1.0 - gripping * 0.55;

  if (soft < 0.16) {
    let swept = smoothstep(0.42, 0.75, noise(vec2f(uv.x * 0.55, uv.y * 0.018) + 7.0)) * (1.0 - smoothstep(0.02, 0.20, worn.x)) * is_road;
    let marble = crumbs(uv, soft, swept * 0.62) * (1.0 - smoothstep(0.05, 0.16, soft));
    colour *= 1.0 - marble * 0.80;
    relief = mix(relief, 0.2, marble);
  }

  let settled = clamp(worn.y * mix(1.35, 0.75, clamp(grain * 0.5, 0.0, 1.0)) + (1.0 - is_road) * 0.18, 0.0, 1.0) * (1.0 - paint * 0.5) * mix(1.0, smoothstep(0.35, 1.15, laid.x), is_road);
  colour = mix(colour, vec3f(0.205, 0.183, 0.148), settled * 0.46);
  rough = mix(rough, 0.95, settled);

  let roll = vec3f(noise(uv * vec2f(0.55, 0.16)) - 0.5, 0.0, noise(uv * vec2f(0.4, 0.22) + 30.0) - 0.5) * 0.022;
  s.metallic = 0.30 * (1.0 - paint) * (1.0 - settled * 0.5);
  s.albedo = colour * mix(1.0, 1.30, s.metallic);
  s.roughness = rough;
  let dome = (fine.lean * fine_seen * 0.42 + coarse.lean * coarse_seen * 0.20) * relief;
  let facet = normalize(stone.normal + vec3f(dome, 0.0));
  s.normal = perturb(normalize(n + roll), vec3f(1.0, 0.0, 0.0), facet, mix(relief * near, 0.62, max(fine_seen, coarse_seen * 0.5)));
  s.occlusion = mix(1.0, clamp(0.55 + grain * 0.45, 0.4, 1.0), near * 0.8);
  return s;
}
