@group(2) @binding(0) var person_colour: texture_2d_array<f32>;
@group(2) @binding(1) var person_relief: texture_2d_array<f32>;
@group(2) @binding(2) var person_moves: texture_2d<f32>;

struct PersonIn {
  @location(0) pos: vec3f,
  @location(1) normal: vec4f,
  @location(2) tangent: vec4f,
  @location(3) uv: vec2f,
  @location(4) bones: vec4u,
  @location(5) share: vec4f,
  @location(6) place: vec4f,
  @location(7) act: vec4f,
  @location(8) look: vec4f,
}

struct PersonOut {
  @builtin(position) clip: vec4f,
  @location(0) world: vec3f,
  @location(1) normal: vec3f,
  @location(2) tangent: vec4f,
  @location(3) uv: vec2f,
  @location(4) rest: vec4f,
  @location(5) @interpolate(flat) look: vec4f,
  @location(6) @interpolate(flat) layer: f32,
  @location(7) @interpolate(flat) part: i32,
  @location(8) before: vec4f,
}

const MOVE_FRAMES: f32 = 32.0;
const MOVE_SLOTS: i32 = 32;

struct Turn { a: vec4f, b: vec4f, c: vec4f }

fn turn_at(act: vec4f, slot: u32) -> Turn {
  let t = fract(frame.options.z * act.w + act.y) * MOVE_FRAMES;
  let first = i32(t) % 32;
  let next = (first + 1) % 32;
  let share = fract(t);
  let row = i32(act.x);
  let x = first * MOVE_SLOTS * 3 + i32(slot) * 3;
  let y = next * MOVE_SLOTS * 3 + i32(slot) * 3;
  return Turn(
    mix(textureLoad(person_moves, vec2i(x, row), 0), textureLoad(person_moves, vec2i(y, row), 0), share),
    mix(textureLoad(person_moves, vec2i(x + 1, row), 0), textureLoad(person_moves, vec2i(y + 1, row), 0), share),
    mix(textureLoad(person_moves, vec2i(x + 2, row), 0), textureLoad(person_moves, vec2i(y + 2, row), 0), share),
  );
}

fn turned_by(turn: Turn, p: vec4f) -> vec3f {
  return vec3f(dot(turn.a, p), dot(turn.b, p), dot(turn.c, p));
}

fn under_hat(p: vec3f, hat: i32) -> vec3f {
  let line = 0.030 - (p.x - 0.007) * 0.18;
  if (hat == 1 && p.y > line) {
    let size = vec3f(0.103, 0.100, 0.089);
    let q = (p - vec3f(0.007, line, 0.0)) / size;
    return vec3f(0.007, line, 0.0) + q / max(length(q), 1.0) * size;
  }
  if (hat == 3 && p.y > -0.16) {
    let q = p / vec3f(0.125, 0.130, 0.108);
    return q / max(length(q), 1.0) * vec3f(0.125, 0.130, 0.108);
  }
  return p;
}

struct Stance { pos: vec3f, normal: vec3f, tangent: vec3f, rest: vec3f }

fn posed_person(in: PersonIn, part: i32) -> Stance {
  var out: Stance;
  out.rest = in.pos;
  var p = vec4f(in.pos, 1.0);
  if (part >= 6) {
    let left = turned_by(turn_at(in.act, 29u), vec4f(0.02, 0.0, 0.02, 1.0));
    let right = turned_by(turn_at(in.act, 30u), vec4f(0.02, 0.0, 0.02, 1.0));
    let face = turned_by(turn_at(in.act, 28u), vec4f(-0.05, -0.03, 0.0, 1.0));
    let across = left - right;
    let two = length(across) < 0.42;
    let held = select(turned_by(turn_at(in.act, 30u), vec4f(0.03, 0.0, 0.045, 1.0)), mix(right, left, 0.5), two);
    let back = normalize(face - held);
    let line = select(vec3f(0.0, 1.0, 0.0), across, two);
    let long = heading(line - back * dot(line, back), across(back));
    let short = cross(back, long);
    let facing = mat3x3f(long, short, back);
    out.pos = held + facing * in.pos;
    out.normal = facing * in.normal.xyz;
    out.tangent = long;
    return out;
  }
  if (part == 5) { p.x += sin(in.pos.z * 11.0 - frame.options.z * 7.0 + in.act.y * 20.0) * 0.045 * in.pos.z / 0.4; }
  let hat = i32(in.look.w) % 4;
  if (part == 0) {
    out.rest = turned_by(turn_at(in.act, 31u), p);
    if (hat != 0 && in.bones.x == 5u) {
      out.pos = turned_by(turn_at(in.act, 28u), vec4f(under_hat(out.rest, hat) - out.rest, 0.0)) * in.share.x;
    }
  }
  for (var k = 0; k < 4; k++) {
    if (in.share[k] <= 0.0) { break; }
    let turn = turn_at(in.act, in.bones[k]);
    out.pos += turned_by(turn, p) * in.share[k];
    out.normal += turned_by(turn, vec4f(in.normal.xyz, 0.0)) * in.share[k];
    out.tangent += turned_by(turn, vec4f(in.tangent.xyz, 0.0)) * in.share[k];
  }
  return out;
}

fn person_facing(in: PersonIn) -> mat3x3f {
  let c = cos(in.place.w);
  let s = sin(in.place.w);
  return mat3x3f(vec3f(c, 0.0, s), vec3f(0.0, 1.0, 0.0), vec3f(-s, 0.0, c));
}

@vertex fn person_shadow_vertex(in: PersonIn) -> @builtin(position) vec4f {
  let p = posed_person(in, i32(round(in.normal.w * 127.0)));
  return frame.view_proj * vec4f(in.place.xyz + person_facing(in) * p.pos, 1.0);
}

@vertex fn person_vertex(in: PersonIn) -> PersonOut {
  let part = i32(round(in.normal.w * 127.0));
  let p = posed_person(in, part);
  let facing = person_facing(in);
  var out: PersonOut;
  out.world = in.place.xyz + facing * p.pos;
  out.normal = facing * p.normal;
  out.tangent = vec4f(facing * p.tangent, in.tangent.w);
  out.uv = in.uv;
  out.rest = vec4f(p.rest, in.normal.x);
  out.look = in.look;
  out.layer = in.act.z;
  out.part = part;
  out.clip = frame.view_proj * vec4f(out.world, 1.0);
  out.before = frame.previous_view_proj * vec4f(out.world, 1.0);
  return out;
}

fn is_at_home(look: vec4f) -> bool {
  return hash21(vec2f(look.y * 83.0 + 5.0, look.x * 71.0)) < abs(frame.fans.w);
}

fn supported(look: vec4f) -> f32 {
  if (is_at_home(look)) { return select(-1.0, frame.fans.x, frame.fans.w < 0.0); }
  let pick = hash21(vec2f(look.x * 97.0, look.y * 61.0));
  if (pick > 0.52) { return -1.0; }
  let way = pick / 0.52;
  if (way < 0.26) { return 3.0; }
  if (way < 0.46) { return 0.0; }
  if (way < 0.62) { return 2.0; }
  if (way < 0.76) { return 1.0; }
  return floor(4.0 + (way - 0.76) / 0.24 * 6.99);
}

fn worn_logo(colour: vec3f, team: f32, at: vec2f, dx: vec2f, dy: vec2f) -> vec3f {
  let inside = step(vec2f(0.0), at) * step(at, vec2f(1.0));
  if (inside.x * inside.y <= 0.0) { return colour; }
  let light = step(0.30, dot(colour, vec3f(0.2126, 0.7152, 0.0722)));
  let cell = vec2f(0.5, 1.0 / 11.0);
  let art = textureSampleGrad(emblems, tiled, (vec2f(light, team) + at) * cell, dx * cell, dy * cell);
  return mix(colour, art.rgb * 0.8, art.a);
}

struct Cloth { colour: vec3f, team: f32 }

fn shirt_pick(look: vec4f) -> f32 {
  return floor(look.x * 15.99) * 16.0 + floor(look.y * 15.99);
}

fn wardrobe(look: vec4f) -> Cloth {
  if (look.z >= 0.0) {
    let side = select(look.z, frame.viewport.w, look.z > 89.5);
    return Cloth(dressed(side).back, side);
  }
  let team = supported(look);
  if (team >= 0.0) { return Cloth(team_tones(u32(team)).back, team); }
  if (is_at_home(look)) { return Cloth(frame.fans.rgb * mix(0.62, 1.0, fract(look.y * 7.7)), -1.0); }
  return Cloth(printed_shirt(vec2f(0.0), shirt_pick(look), vec2f(1.0)), -1.0);
}

fn person_surface(in: PersonOut, front: bool) -> Surface {
  let base = heading(in.normal, vec3f(0.0, 1.0, 0.0));
  let cloth = wardrobe(in.look);
  let crew = in.look.z >= 0.0;
  let rest = in.rest.xyz;
  let dx = dpdx(rest);
  let dy = dpdy(rest);
  var s = plain_surface(base);
  s.occlusion = 0.92;
  let ink = select(shirt_colour(fract(in.look.x * 11.0), 0.9), team_trim(u32(max(cloth.team, 0.0))), cloth.team >= 0.0);
  let base_tone = team_tones(u32(max(cloth.team, 0.0))).back;
  let pale = crew && dot(base_tone, vec3f(0.2126, 0.7152, 0.0722)) > 0.42;
  switch (in.part) {
    case 0: {
      let honoured = in.look.w > 15.5;
      let sheet = select(i32(in.layer), i32(in.look.y), honoured && in.uv.x > 0.6672);
      let texel = textureSample(person_colour, clamped, in.uv, sheet);
      let packed = textureSample(person_relief, clamped, in.uv, sheet).xy * 2.0 - 1.0;
      let hair = in.uv.x > 0.6672 && in.uv.y > 0.5005;
      let below = crew && rest.y - abs(rest.z) * 0.16 < -0.215;
      let head = in.uv.x > 0.6672 && !hair && !below;
      let bumps = vec3f(packed.x * in.tangent.w, packed.y, sqrt(max(1.0 - dot(packed, packed), 0.05)));
      s.normal = perturb(base, in.tangent.xyz, bumps, 1.0);
      s.coat_normal = base;
      var colour = texel.rgb;
      if (!hair && !head) {
        var mask = texel.a * select(1.0, 0.0, in.uv.x > 0.6672);
        var folds = texel.r * 4.0;
        var dye = cloth.colour;
        if (crew) {
          let suit = in.look.w % 4.0 > 2.5;
          let arm = smoothstep(0.235, 0.24, abs(rest.z)) * step(rest.y, 0.0);
          let leg = step(rest.y, -0.80);
          let outer = smoothstep(0.150, 0.154, abs(rest.z)) * leg;
          let cuff = band(abs(rest.z), 0.33, 0.365, 0.002) * arm;
          dye = mix(dye, ink, clamp(max(cuff, select(0.0, outer, suit || honoured)), 0.0, 1.0));
          let fine = max(fwidth(rest.y), 0.0004);
          let side = abs(rest.z);
          let trunk = step(-0.82, rest.y) * (1.0 - arm);
          let dark = vec3f(0.020, 0.021, 0.025);
          if (honoured) {
            let covered = trunk * step(side, 0.17) * step(rest.y - side * 0.16, -0.205);
            let smoothed = trunk * smoothstep(-0.95, -0.80, rest.y);
            let facing = step(in.rest.w, 0.0);
            mask = max(mask, covered);
            folds = mix(mix(folds, 1.0, covered * (1.0 - texel.a)), 1.0, smoothed * 0.9);
            s.normal = heading(mix(s.normal, base, smoothed * 0.9), base);
            let flank = smoothstep(-fine, fine, side - 0.112 - smoothstep(-0.72, -0.30, rest.y) * 0.052) * trunk;
            let piping = band(side - 0.112 - smoothstep(-0.72, -0.30, rest.y) * 0.052, -0.007, 0.0, fine) * trunk;
            let sleeve = band(side, 0.40, 0.47, fine) * arm;
            let belt = band(rest.y, -0.862, -0.822, fine) * (1.0 - arm);
            let buckle = belt * step(side, 0.030) * facing;
            let collar = smoothstep(-0.238 - fine, -0.238 + fine, rest.y - side * 0.16) * step(side, 0.11);
            let zip = band(side, 0.0, 0.0032, fine) * step(-0.822, rest.y) * facing;
            dye = mix(dye, select(dark, ink, pale), flank * 0.92);
            dye = mix(dye, ink, max(piping, sleeve));
            dye = mix(dye, dark, max(belt, collar));
            dye = mix(dye, vec3f(0.32), max(buckle, zip * 0.6));
          } else if (!suit) {
            let slope = side - 0.128 - smoothstep(-0.62, -0.30, rest.y) * 0.030;
            let panel = smoothstep(-fine, fine, slope) * trunk * step(rest.y, -0.27);
            let piping = band(slope, -0.0045, 0.0, fine) * trunk * step(rest.y, -0.27);
            dye = mix(mix(dye, dark, panel), ink, piping);
            let collar = smoothstep(-0.236 - fine, -0.236 + fine, rest.y - side * 0.16) * step(side, 0.105);
            let opening = band(side, 0.0085, 0.0100, fine) * step(-0.385, rest.y) * step(in.rest.w, 0.0);
            let button = (1.0 - smoothstep(0.0036, 0.0036 + fine, length(vec2f(side, (fract(rest.y / 0.042) - 0.5) * 0.042)))) * step(-0.375, rest.y) * step(in.rest.w, 0.0);
            let covered = trunk * step(side, 0.17) * step(rest.y - side * 0.16, -0.215) * (1.0 - mask);
            folds = mix(folds, 1.0, covered);
            mask = max(mask, covered);
            let yoke = trunk * smoothstep(-0.45, -0.38, rest.y);
            folds = mix(folds, 1.0, yoke * 0.85);
            s.normal = heading(mix(s.normal, base, yoke), base);
            dye = mix(dye, vec3f(0.013, 0.014, 0.017), smoothstep(-0.725, -0.728, rest.y));
            dye = mix(dye, dark, collar);
            dye = mix(dye * (1.0 - opening * 0.55), vec3f(0.55), button * (1.0 - collar) * 0.4);
          }
          if (suit) {
            let below = 1.0 - smoothstep(-0.846 - fine, -0.846 + fine, rest.y + side * 0.10);
            let flank = smoothstep(-fine, fine, side - 0.118 - smoothstep(-0.70, -0.32, rest.y) * 0.045) * trunk;
            let sleeve = smoothstep(0.42 - fine, 0.42 + fine, side) * arm;
            let trouser = below * (1.0 - arm);
            let mark = band(side, 0.146, 0.158, fine) * trouser;
            let knee = band(rest.y, -1.130, -1.020, fine) * trouser * step(in.rest.w, 0.0);
            dye = mix(dye, dark, max(trouser, sleeve));
            dye = mix(dye, select(dark, ink, pale), flank * 0.92 * (1.0 - trouser));
            dye = mix(dye, cloth.colour, mark);
            dye = mix(dye, vec3f(0.040, 0.041, 0.046), knee);
            dye = mix(dye, vec3f(0.013, 0.014, 0.017), band(rest.y + side * 0.10, -0.846, -0.812, fine) * trunk);
          }
          dye *= mix(0.62, 1.10, creases(vec3f(rest.z, rest.y * 0.5, rest.y * 0.8 + in.look.x) * 0.75));
        }
        if (cloth.team < 0.0 && in.rest.w < 0.0 && !is_at_home(in.look)) {
          let torso = vec2f(-rest.z / 0.19, (rest.y + 0.80) / 0.60);
          let wide = vec2f(length(vec2f(dx.z, dy.z)) / 0.19, length(vec2f(dx.y, dy.y)) / 0.60);
          if (torso.y > 0.0 && torso.y < 1.0 && abs(torso.x) < 1.0) { dye = printed_shirt(torso, shirt_pick(in.look), wide); }
        }
        colour = mix(colour, dye * folds, mask);
        s.roughness = mix(0.72, 0.86, mask);
        if (crew) {
          let shoe = 1.0 - smoothstep(-1.495, -1.490, rest.y);
          colour = mix(colour, vec3f(0.024, 0.025, 0.029) * clamp(dot(texel.rgb, vec3f(0.6, 1.2, 0.2)), 0.5, 1.4), shoe);
        }
        if (crew && in.look.w % 4.0 > 2.5) {
          let bare = 1.0 - smoothstep(0.35, 0.65, mask);
          let hand = max(bare * smoothstep(0.235, 0.24, abs(rest.z)) * step(-0.80, rest.y), smoothstep(0.498, 0.502, abs(rest.z)));
          let foot = bare * step(rest.y, -0.80);
          let shade = clamp(dot(texel.rgb, vec3f(0.3, 0.6, 0.1)) * 2.2, 0.35, 1.3);
          let knuckle = smoothstep(0.35, 0.65, fract(rest.z * 38.0)) * smoothstep(0.35, 0.65, fract(rest.y * 38.0));
          colour = mix(colour, mix(vec3f(0.026, 0.027, 0.031), vec3f(0.060, 0.062, 0.068), knuckle) * max(shade, 0.7), hand);
          colour = mix(colour, vec3f(0.022, 0.023, 0.027) * shade, foot);
          s.roughness = mix(s.roughness, 0.62, max(hand, foot));
          let neck = bare * step(-0.36, rest.y) * (1.0 - smoothstep(0.200, 0.235, abs(rest.z)));
          colour = mix(colour, vec3f(0.030, 0.031, 0.036) * shade, neck);
        }
        if (cloth.team >= 0.0 && mask > 0.4) {
          let forward = in.rest.w < 0.0;
          let size = select(select(vec2f(0.20, 0.10), vec2f(0.24, 0.12), !forward), vec2f(0.26, 0.13), in.look.w % 4.0 > 2.5 || in.look.w > 15.5);
          let centre = vec2f(0.0, select(-0.40, -0.44, forward));
          let hand = select(-1.0, 1.0, forward);
          let at = vec2f((rest.z * hand - centre.x) / size.x + 0.5, (centre.y - rest.y) / size.y + 0.5);
          let step_x = vec2f(dx.z * hand / size.x, -dx.y / size.y);
          let step_y = vec2f(dy.z * hand / size.x, -dy.y / size.y);
          colour = worn_logo(colour, cloth.team, at, step_x, step_y);
        }
      } else if (head) {
        s.roughness = 0.50;
        s.translucency = 0.05;
        if (crew && in.look.w % 4.0 > 2.5) {
          colour = vec3f(0.030, 0.031, 0.036);
          s.roughness = 0.92;
          s.translucency = 0.0;
        }
      } else {
        s.roughness = 0.62;
      }
      s.albedo = colour;
    }
    case 1: {
      let helmet = in.look.w % 4.0 > 2.5;
      s.albedo = cloth.colour;
      s.roughness = 0.88;
      if (helmet) {
        let stripe = band(abs(rest.z), 0.028, 0.050, 0.0015) * step(0.0, rest.y) + band(rest.y, -0.098, -0.080, 0.0015);
        s.albedo = mix(select(cloth.colour, base_tone, pale), ink, clamp(stripe, 0.0, 1.0));
        s.roughness = 0.22;
        s.coat = 0.9;
      } else {
        let brim = step(rest.x, -0.102) * step(rest.y, 0.0535);
        s.albedo = mix(cloth.colour, ink * 0.8, brim * step(0.5, fract(in.look.y * 9.0)));
        if (cloth.team >= 0.0 && rest.x < 0.0) {
          let size = vec2f(0.070, 0.040);
          let at = vec2f(rest.z / size.x + 0.5, (0.088 - rest.y) / size.y + 0.5);
          s.albedo = worn_logo(s.albedo, cloth.team, at, vec2f(dx.z / size.x, -dx.y / size.y), vec2f(dy.z / size.x, -dy.y / size.y));
        }
      }
    }
    case 2: { s.albedo = vec3f(0.016, 0.017, 0.019); s.roughness = 0.38; }
    case 3: {
      let sight = reflect(heading(in.world - frame.eye.xyz, vec3f(0.0, 0.0, -1.0)), base);
      let film = mix(vec3f(0.30, 0.36, 0.55), vec3f(0.62, 0.42, 0.24), smoothstep(-0.5, 0.7, sight.y + sight.x * 0.35));
      let horizon = smoothstep(-0.06, 0.05, sight.y);
      let seal = smoothstep(0.0375, 0.0400, abs(rest.y));
      s.albedo = mix(film * mix(0.42, 1.0, horizon * smoothstep(-0.05, 0.6, sight.y)), vec3f(0.012), seal);
      s.metallic = 1.0 - seal;
      s.roughness = mix(0.10, 0.5, seal);
      s.coat = 1.0 - seal;
    }
    case 4: { s.albedo = mix(vec3f(0.60, 0.60, 0.58), cloth.colour, band(rest.y, -0.02, 0.03, 0.002)); s.roughness = 0.6; }
    case 5: {
      let side = select(cloth.team, floor(in.look.x * 10.99), cloth.team < 0.0);
      let tone = team_tones(u32(side));
      let hand = select(1.0, -1.0, in.rest.w < 0.0);
      let size = vec2f(0.40, 0.20);
      let at = vec2f((rest.z - 0.274) * hand / size.x + 0.5, (rest.y + 0.44) / size.y + 0.5);
      let own = cloth.team < 0.0 && is_at_home(in.look);
      s.albedo = worn_logo(select(tone.back, cloth.colour, own), side, at + select(0.0, 9.0, own), vec2f(dx.z * hand, dx.y) / size, vec2f(dy.z * hand, dy.y) / size);
      s.roughness = 0.9;
      s.translucency = 0.2;
    }
    case 7: { s.albedo = vec3f(0.016, 0.017, 0.019); s.roughness = 0.25; }
    default: { s.albedo = vec3f(0.02); s.roughness = 0.08; s.emission = vec3f(0.10, 0.13, 0.17); }
  }
  if (!crew) { s.albedo *= mix(1.0, 0.40, after_dark()); }
  if (!front) { s.normal = -s.normal; }
  return s;
}

fn person_cover(in: PersonOut) -> f32 {
  let texel = textureSample(person_colour, clamped, in.uv, i32(in.layer));
  if (in.part != 0 || in.uv.x < 0.6672 || in.uv.y < 0.5005) { return 1.0; }
  return clamp((texel.a - 0.42) / max(fwidth(texel.a), 0.10) + 0.5, 0.0, 1.0);
}

@fragment fn person_fragment(in: PersonOut, @builtin(front_facing) front: bool) -> @location(0) vec4f {
  let cover = person_cover(in);
  if (cover < 0.06) { discard; }
  let s = person_surface(in, front);
  return vec4f(haze(shade_from(s, in.world, in.world + normalize(in.normal) * 0.03, in.clip.xy), in.world), cover);
}

@fragment fn person_thin(in: PersonOut) -> Thin {
  if (person_cover(in) < 0.5) { discard; }
  let now = frame.view_proj * vec4f(in.world, 1.0);
  return Thin(vec4f(motion(now, in.before), encode_normal(normalize(in.normal))));
}
