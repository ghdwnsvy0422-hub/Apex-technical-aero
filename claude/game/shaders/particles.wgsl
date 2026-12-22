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
}

@vertex fn puff_vertex(@builtin(vertex_index) index: u32, puff: Puff) -> PuffOut {
  let corner = array<vec2f, 6>(vec2f(-1.0, -1.0), vec2f(1.0, -1.0), vec2f(1.0, 1.0), vec2f(-1.0, -1.0), vec2f(1.0, 1.0), vec2f(-1.0, 1.0))[index];
  let toward = normalize(frame.eye.xyz - puff.pos);
  var right = normalize(cross(vec3f(0.0, 1.0, 0.0), toward));
  var up = cross(toward, right);
  var extent = vec2f(puff.size);
  if (puff.look.w > 1.5) {
    let along = normalize(puff.velocity + vec3f(1e-4));
    up = along;
    right = normalize(cross(along, toward));
    extent = vec2f(0.006, 0.02 + length(puff.velocity) * 0.008);
  } else {
    let angle = puff.look.z * 6.28 + puff.age * (puff.look.z - 0.5);
    let turned = right * cos(angle) + up * sin(angle);
    up = up * cos(angle) - right * sin(angle);
    right = turned;
  }
  var out: PuffOut;
  out.world = puff.pos + right * corner.x * extent.x + up * corner.y * extent.y;
  out.uv = corner;
  out.look = puff.look;
  out.age = puff.age;
  out.clip = frame.view_proj * vec4f(out.world, 1.0);
  return out;
}

@fragment fn puff_fragment(in: PuffOut) -> @location(0) vec4f {
  let life = in.age / in.look.x;
  if (in.look.w > 1.5) {
    let heat = 1.0 - life;
    return vec4f(vec3f(60.0, 22.0, 5.0) * heat, 0.0);
  }
  let radius = length(in.uv);
  let texture_noise = layered_noise(in.uv * 1.7 + in.look.z * 50.0 + in.age * 0.35);
  var density = smoothstep(1.0, 0.15, radius + (texture_noise - 0.5) * 0.9);
  density *= in.look.y * (1.0 - life) * smoothstep(0.0, 0.06, life);
  let depth = textureLoad(scene_depth, vec2i(in.clip.xy), 0);
  let behind = 0.1 / max(depth, 1e-5) - 0.1 / max(in.clip.z, 1e-5);
  density *= clamp(behind / 0.5, 0.0, 1.0);
  if (density < 0.003) { discard; }
  let albedo = select(vec3f(0.30, 0.25, 0.18), vec3f(0.62), in.look.w < 0.5);
  let up = vec3f(0.0, 1.0, 0.0);
  let light = sky_irradiance(up) / PI + frame.sun_colour.rgb * sun_visibility(in.world, up, in.clip.xy) * 0.30 / PI * (1.0 + texture_noise) + lamp_glow(in.world) * 0.35 / PI;
  return vec4f(haze(albedo * light, in.world) * density, density);
}
