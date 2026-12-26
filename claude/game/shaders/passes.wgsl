struct Thin {
  @location(0) data: vec4f,
}

fn encode_normal(n: vec3f) -> vec2f {
  let p = n.xy / (abs(n.x) + abs(n.y) + abs(n.z));
  if (n.z >= 0.0) { return p; }
  return (1.0 - abs(p.yx)) * select(vec2f(-1.0), vec2f(1.0), p >= vec2f(0.0));
}

fn motion(now: vec4f, before: vec4f) -> vec2f {
  return (now.xy / now.w - frame.lens.xy - before.xy / max(before.w, 0.01)) * vec2f(0.5, -0.5);
}

@fragment fn ground_thin(in: GroundOut) -> Thin {
  return Thin(vec4f(motion(in.now, in.before), encode_normal(normalize(in.normal))));
}

@fragment fn object_thin(in: ObjectOut, @builtin(front_facing) front: bool) -> Thin {
  if (is_pillar(in.local) || (in.material == 14u && object.params.x <= 0.5) || (in.material == 20u && object.params.x > 0.5)) { discard; }
  let n = normalize(in.normal) * select(-1.0, 1.0, front);
  return Thin(vec4f(motion(in.now, in.before), encode_normal(n)));
}

@fragment fn tree_thin(in: TreeOut) -> Thin {
  if (in.fade < 0.5 || tree_alpha(in).a < 0.4) { discard; }
  let n = normalize(frame.eye.xyz - in.world);
  return Thin(vec4f(motion(in.now, in.before), encode_normal(n)));
}

struct SkyOut {
  @builtin(position) clip: vec4f,
  @location(0) direction: vec3f,
}

@vertex fn sky_vertex(@builtin(vertex_index) index: u32) -> SkyOut {
  let uv = vec2f(f32((index << 1u) & 2u), f32(index & 2u));
  let xy = uv * 2.0 - 1.0;
  let far = frame.inverse_view_proj * vec4f(xy, 0.5, 1.0);
  var out: SkyOut;
  out.clip = vec4f(xy, 0.0, 1.0);
  out.direction = far.xyz / far.w - frame.eye.xyz;
  return out;
}

fn far_towers(direction: vec3f, behind: vec3f, pw: f32) -> vec3f {
  var colour = behind;
  let turn = atan2(direction.x, -direction.z) / (2.0 * PI) + 0.5;
  let night = clamp(frame.lens.w / 3.0, 0.0, 1.0);
  for (var layer = 0; layer < 2; layer++) {
    let count = select(300.0, 440.0, layer == 0);
    let place = turn * count;
    let cell = floor(place);
    let across = fract(place);
    let pick = hash21(vec2f(cell, f32(layer) * 17.0 + 3.0));
    let other = hash21(vec2f(cell, f32(layer) * 17.0 + 9.0));
    let centre = 0.45 + 0.55 * smoothstep(0.35, 0.75, 0.5 + 0.5 * sin(turn * 18.85 + 1.3) * sin(turn * 43.98 + 0.4));
    let tall = 0.012 + (0.016 + 0.080 * pick * pick) * centre * select(1.0, 0.72, layer == 0);
    let broad = 0.30 + 0.20 * other;
    let wide = pw * count / (2.0 * PI);
    let inside = (1.0 - smoothstep(broad - wide, broad + wide, abs(across - 0.5))) * (1.0 - smoothstep(tall - pw, tall + pw, direction.y));
    if (inside <= 0.0) { continue; }
    let grid = vec2f(across * 14.0, direction.y * 620.0);
    let coarse = smoothstep(0.35, 1.1, pw * 620.0);
    let on = step(0.60, hash21(floor(grid) + cell * 3.0)) * step(0.22, fract(grid.x)) * step(0.35, fract(grid.y));
    let lit = mix(on, 0.16, coarse);
    let warm = mix(vec3f(1.0, 0.66, 0.34), vec3f(0.62, 0.78, 1.0), step(0.72, other));
    let crown = step(0.55, other) * smoothstep(tall - 0.0024, tall - 0.0012, direction.y);
    let hues = array<vec3f, 4>(vec3f(1.0, 0.10, 0.45), vec3f(0.10, 0.60, 1.0), vec3f(1.0, 0.50, 0.10), vec3f(0.55, 0.15, 1.0));
    let crown_hue = select(vec3f(1.0, 0.80, 0.60) * 0.5, hues[u32(pick * 3.99)], frame.runoff.w > 0.5);
    let glow = (warm * lit * 0.35 + crown_hue * crown * 0.7) * night * select(1.0, 0.6, layer == 0);
    let corner = 0.5 + (other - 0.5) * 0.36;
    let side = select(1.12, 0.84, across > corner);
    let floors = smoothstep(0.30, 0.42, fract(grid.y * 0.62)) * smoothstep(0.10, 0.24, fract(grid.x * 0.8));
    let panes = mix(1.0 - 0.17 * floors, 0.90, coarse);
    let tint = mix(vec3f(1.05, 1.0, 0.94), vec3f(0.94, 1.0, 1.06), pick);
    let day = select(0.80, 0.90, layer == 0) * side * panes * tint;
    let hazy = behind * mix(day, vec3f(0.45), night);
    colour = mix(colour, hazy + glow, inside);
  }
  return colour;
}

@fragment fn sky_fragment(in: SkyOut) -> @location(0) vec4f {
  let direction = normalize(in.direction);
  let angle = atan2(direction.x, -direction.z) + frame.eye.w;
  let uv = vec2f(fract(angle / (2.0 * PI) + 0.5), acos(clamp(direction.y, -1.0, 1.0)) / PI);
  let colour = textureSampleLevel(sky_map, tiled, uv, 0.0).rgb;
  let low = textureSampleLevel(sky_cube, clamped, normalize(vec3f(direction.x, max(direction.y, 0.03), direction.z)), 4.5).rgb;
  let horizon = 1.0 - smoothstep(-0.02, 0.10, direction.y);
  let sun = smoothstep(0.99996, 0.999985, dot(direction, frame.sun_direction.xyz)) * frame.sun_direction.w;
  var open_sky = mix(colour, low * vec3f(0.93, 0.98, 1.05), horizon * 0.85);
  let pw = length(fwidth(direction));
  let city = clamp(frame.lens.w / 3.0, 0.0, 1.0) * step(0.1, frame.runoff.w);
  if (city > 0.0) {
    let hue = mix(vec3f(0.105, 0.070, 0.042), vec3f(0.105, 0.058, 0.060), step(0.5, frame.runoff.w));
    open_sky += hue * city * (0.8 * exp(-max(direction.y, 0.0) * 7.0) + 0.05 * exp(-max(direction.y, 0.0) * 2.0));
  }
  if (frame.runoff.w > 0.1 && direction.y < 0.09) { open_sky = far_towers(direction, open_sky, pw); }
  return vec4f(open_sky + frame.sun_colour.rgb / max(frame.sun_colour.r, 0.001) * sun, 1.0);
}
