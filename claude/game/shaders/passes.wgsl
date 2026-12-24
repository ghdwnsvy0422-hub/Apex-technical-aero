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

@fragment fn sky_fragment(in: SkyOut) -> @location(0) vec4f {
  let direction = normalize(in.direction);
  let angle = atan2(direction.x, -direction.z) + frame.eye.w;
  let uv = vec2f(fract(angle / (2.0 * PI) + 0.5), acos(clamp(direction.y, -1.0, 1.0)) / PI);
  let colour = textureSampleLevel(sky_map, tiled, uv, 0.0).rgb;
  let low = textureSampleLevel(sky_cube, clamped, normalize(vec3f(direction.x, max(direction.y, 0.03), direction.z)), 4.5).rgb;
  let horizon = 1.0 - smoothstep(-0.02, 0.10, direction.y);
  let sun = smoothstep(0.99996, 0.999985, dot(direction, frame.sun_direction.xyz)) * frame.sun_direction.w;
  return vec4f(mix(colour, low * vec3f(0.93, 0.98, 1.05), horizon * 0.85) + frame.sun_colour.rgb / max(frame.sun_colour.r, 0.001) * sun, 1.0);
}
