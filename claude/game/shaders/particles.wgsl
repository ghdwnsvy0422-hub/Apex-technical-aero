@group(0) @binding(14) var scene_depth: texture_depth_2d;

struct Puff {
  @location(0) pos: vec3f,
  @location(1) size: f32,
  @location(2) velocity: vec3f,
  @location(3) age: f32,
  @location(4) look: vec4f,
}

struct PuffOut {
  @builtin(position) clip: vec4f,
  @location(0) world: vec3f,
  @location(1) uv: vec2f,
  @location(2) @interpolate(flat) look: vec4f,
  @location(3) @interpolate(flat) age: f32,
  @location(4) @interpolate(flat) away: f32,
}

@vertex fn puff_vertex(@builtin(vertex_index) index: u32, puff: Puff) -> PuffOut {
  let corner = array<vec2f, 6>(vec2f(-1.0, -1.0), vec2f(1.0, -1.0), vec2f(1.0, 1.0), vec2f(-1.0, -1.0), vec2f(1.0, 1.0), vec2f(-1.0, 1.0))[index];
  let raining = puff.look.w > 6.5 && puff.look.w < 7.5;
  let ahead = normalize(vec3f(frame.view_proj[0].w, frame.view_proj[1].w, frame.view_proj[2].w));
  let lens = length(vec3f(frame.view_proj[0].y, frame.view_proj[1].y, frame.view_proj[2].y));
  let off = puff.pos - frame.eye.xyz;
  let pos = select(puff.pos, puff.pos + ahead * dot(off, ahead) * max(lens / 1.9 - 1.0, 0.0), raining);
  let toward = normalize(frame.eye.xyz - pos);
  var right = normalize(cross(vec3f(0.0, 1.0, 0.0), toward));
  var up = cross(toward, right);
  var extent = vec2f(puff.size);
  if (raining) {
    let along = normalize(puff.velocity + vec3f(1e-4));
    up = along;
    right = normalize(cross(along, toward) + vec3f(0.0, 0.0, 1e-4));
    extent = vec2f(max(0.0014, length(off) * 0.00085), 0.05 + length(puff.velocity) * 0.0085);
  } else if (puff.look.w > 1.5 && puff.look.w < 2.5) {
    let along = normalize(puff.velocity + vec3f(1e-4));
    up = along;
    right = normalize(cross(along, toward));
    extent = vec2f(max(0.0045, distance(puff.pos, frame.eye.xyz) * 0.00035) * puff.size, 0.015 + length(puff.velocity) * 0.0065);
  } else if (puff.look.w > 5.5 && puff.look.w < 6.5) {
    let along = puff.velocity - toward * dot(puff.velocity, toward) + vec3f(0.0, 0.6 + puff.look.z, 0.0);
    up = normalize(along + right * (puff.look.z - 0.5) * 1.5 + vec3f(1e-4));
    right = normalize(cross(up, toward) + vec3f(1e-4));
    extent = vec2f(puff.size * 0.86, puff.size * (1.0 + min(length(along) * 0.055, 0.75)));
  } else {
    let angle = puff.look.z * 6.28 + puff.age * (puff.look.z - 0.5) * select(1.0, 24.0, puff.look.w > 2.5);
    let turned = right * cos(angle) + up * sin(angle);
    up = up * cos(angle) - right * sin(angle);
    right = turned;
    if (puff.look.w > 7.5) { extent.y *= 0.62 * cos(puff.age * (5.0 + 6.0 * puff.look.z) + puff.look.z * 40.0); }
  }
  var out: PuffOut;
  out.world = pos + right * corner.x * extent.x + up * corner.y * extent.y;
  out.uv = corner;
  out.look = puff.look;
  out.away = length(off);
  out.age = puff.age;
  out.clip = frame.view_proj * vec4f(out.world, 1.0);
  return out;
}

@fragment fn puff_fragment(in: PuffOut) -> @location(0) vec4f {
  let life = in.age / in.look.x;
  let radius = length(in.uv);
  let kind = u32(in.look.w + 0.5);
  if (kind == 2u) {
    let heat = 1.0 - life;
    let body = smoothstep(1.0, 0.2, abs(in.uv.x)) * smoothstep(1.0, 0.5, abs(in.uv.y));
    let chosen = paint[OWN * HEADER + 14u];
    let glow = mix(mix(vec3f(26.0, 5.0, 0.6), vec3f(90.0, 48.0, 16.0), heat * heat), chosen.rgb * 60.0 * (0.4 + heat), chosen.w);
    return vec4f(glow * (0.25 + heat) * body, 0.0);
  }
  if (kind == 7u) {
    let away = in.away;
    let body = smoothstep(1.0, 0.0, abs(in.uv.x)) * smoothstep(1.0, 0.3, abs(in.uv.y));
    let seen = smoothstep(0.35, 1.6, away) * (1.0 - smoothstep(8.0, 11.0, away));
    let light = sky_irradiance(vec3f(0.0, 1.0, 0.0)) / PI * 1.55 + lamp_glow(in.world) * 0.30;
    let alpha = body * seen * 0.52 * mix(0.5, 1.0, in.look.y);
    return vec4f(light * alpha, alpha);
  }
  if (kind == 5u) {
    let body = smoothstep(1.0, 0.1, radius + (noise(in.uv * 3.0 + in.look.z * 40.0) - 0.5) * 0.7) * (1.0 - life);
    return vec4f(mix(vec3f(16.0, 4.0, 0.7), vec3f(10.0, 12.0, 26.0), smoothstep(0.45, 0.0, radius)) * body, 0.0);
  }
  if (kind > 2u && kind < 5u) {
    let ragged = radius + (noise(in.uv * 2.3 + in.look.z * 70.0) - 0.5) * 0.7;
    if (ragged > 0.72) { discard; }
    let turf = mix(vec3f(0.055, 0.085, 0.022), vec3f(0.085, 0.058, 0.035), step(0.45, in.look.z));
    let matter = select(turf, vec3f(0.34, 0.31, 0.26) * mix(0.6, 1.15, in.look.z), kind == 3u);
    let top = normalize(vec3f(in.uv.x * 0.5, 0.8 + in.uv.y * 0.4, 0.2));
    let lit = sky_irradiance(top) / PI + frame.sun_colour.rgb * sun_visibility(in.world, top, in.clip.xy) * 0.55 / PI + lamp_glow(in.world) * 0.5 / PI;
    return vec4f(haze(matter * lit, in.world), 1.0);
  }
  if (kind == 8u) {
    let pick = fract(in.look.z * 13.7);
    let bright = select(select(select(vec3f(0.80, 0.80, 0.82), vec3f(0.86, 0.58, 0.10), pick > 0.25), vec3f(0.80, 0.05, 0.05), pick > 0.5), vec3f(0.06, 0.24, 0.80), pick > 0.75);
    let top = vec3f(0.0, 1.0, 0.0);
    let glint = 0.55 + 0.45 * cos(in.age * (5.0 + 6.0 * in.look.z) * 2.0);
    let lit = sky_irradiance(top) / PI + frame.sun_colour.rgb * sun_visibility(in.world, top, in.clip.xy) * glint / PI + lamp_glow(in.world) * 0.5 / PI;
    return vec4f(bright * lit, 1.0);
  }
  let swirl = vec2f(noise(in.uv * 1.1 + in.look.z * 31.0 + in.age * 0.5), noise(in.uv * 1.1 + in.look.z * 57.0 - in.age * 0.4)) - 0.5;
  let grain = select(vec2f(1.7), vec2f(3.1, 1.25), kind == 6u);
  let texture_noise = layered_noise(in.uv * grain + swirl * 1.1 + in.look.z * 50.0 + in.age * 0.35);
  var density = smoothstep(1.0, 0.15, radius + (texture_noise - 0.5) * 0.9);
  density *= in.look.y * (1.0 - life) * smoothstep(0.0, 0.06, life);
  let depth = textureLoad(scene_depth, vec2i(in.clip.xy), 0);
  let behind = 0.1 / max(depth, 1e-5) - 0.1 / max(in.clip.z, 1e-5);
  density *= clamp(behind / select(0.5, 1.1, kind == 6u), 0.0, 1.0);
  if (kind == 6u) { density *= mix(0.0, 1.0, smoothstep(1.2, 10.0, distance(in.world, frame.eye.xyz))); }
  if (density < 0.003) { discard; }
  let tinted = paint[OWN * HEADER + 15u];
  let albedo = select(select(vec3f(0.36, 0.30, 0.22), mix(vec3f(0.66), tinted.rgb, tinted.w), in.look.w < 0.5), vec3f(0.80, 0.82, 0.84), kind == 6u);
  let up = vec3f(0.0, 1.0, 0.0);
  let toward = normalize(in.world - frame.eye.xyz);
  let side = normalize(cross(toward, up));
  let bulge = normalize(side * in.uv.x + cross(side, toward) * in.uv.y - toward * 0.7 + (texture_noise - 0.5) * 1.2);
  let facing = clamp(dot(bulge, frame.sun_direction.xyz) * 0.5 + 0.5, 0.0, 1.0);
  let through = pow(max(dot(toward, frame.sun_direction.xyz), 0.0), 6.0) * (1.0 - density) * 1.6;
  let light = sky_irradiance(up) / PI + frame.sun_colour.rgb * sun_visibility(in.world, up, in.clip.xy) * (0.12 + 0.55 * facing * facing + through) / PI * (0.75 + 0.5 * texture_noise) + lamp_glow(in.world) * select(0.35, 0.12, kind == 6u) / PI;
  let thin = select(1.0, mix(1.0, 0.62, clamp(frame.lens.w, 0.0, 1.0)), kind == 6u);
  return vec4f(haze(albedo * light, in.world) * density * thin, density * thin);
}
