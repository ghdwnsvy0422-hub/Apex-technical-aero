struct SkidIn {
  @location(0) from_kind: vec4f,
  @location(1) to_along: vec4f,
  @location(2) side: vec4f,
  @location(3) rest: vec4f,
}

struct SkidOut {
  @builtin(position) clip: vec4f,
  @location(0) world: vec3f,
  @location(1) place: vec3f,
  @location(2) normal: vec3f,
  @location(3) across: vec3f,
  @location(4) @interpolate(flat) kind: u32,
}

@vertex fn skid_vertex(@builtin(vertex_index) index: u32, in: SkidIn) -> SkidOut {
  let corner = array<vec2f, 6>(vec2f(-1.0, 0.0), vec2f(1.0, 0.0), vec2f(1.0, 1.0), vec2f(-1.0, 0.0), vec2f(1.0, 1.0), vec2f(-1.0, 1.0))[index];
  let first = in.side.xyz;
  let second = vec3f(in.side.w, in.rest.xy);
  let side = mix(first, second, corner.y);
  let ahead = in.to_along.xyz - in.from_kind.xyz;
  let n = normalize(cross(side, ahead));
  let kind = u32(in.from_kind.w + 0.5);
  let wide = select(1.0, 1.35, kind == 2u);
  var out: SkidOut;
  out.normal = select(-n, n, n.y > 0.0);
  out.across = normalize(side);
  out.world = mix(in.from_kind.xyz, in.to_along.xyz, corner.y) + side * corner.x * wide + out.normal * 0.033;
  out.place = vec3f(corner.x, in.to_along.w + select(length(ahead) * corner.y, 0.0, kind == 4u), mix(in.rest.z, in.rest.w, corner.y));
  out.kind = kind;
  out.clip = frame.view_proj * vec4f(out.world, 1.0);
  out.clip.z *= 1.002;
  return out;
}

@fragment fn skid_fragment(in: SkidOut) -> @location(0) vec4f {
  let x = in.place.x;
  let along = in.place.y;
  let strength = in.place.z;
  let edge = 1.0 - smoothstep(0.80, 1.0, abs(x));
  let soft = max(length(fwidth(in.world)), 1e-4);
  let near = exp(-soft * 60.0);
  let grit = noise(in.world.xz * 95.0) * 0.6 + noise(in.world.xz * 210.0) * 0.4;
  let clumps = layered_noise(in.world.xz * 7.0);
  if (in.kind == 4u) {
    let shape = (1.0 - smoothstep(0.72, 1.0, abs(x))) * strength;
    let calm = mix(vec3f(0.02, 0.62, 0.16), vec3f(0.95, 0.62, 0.02), smoothstep(0.05, 0.5, along));
    let tone = mix(calm, vec3f(0.95, 0.03, 0.02), smoothstep(0.5, 0.95, along));
    var paint = plain_surface(normalize(in.normal));
    paint.albedo = tone;
    paint.roughness = 0.9;
    paint.coat_normal = normalize(in.normal);
    let lit = shade(paint, in.world, in.clip.xy) * 1.4 + tone * 0.05;
    return vec4f(haze(lit, in.world) * shape, shape);
  }
  let lines = noise(vec2f(x * 13.0 + 40.0, along * 0.35)) * 0.6 + noise(vec2f(x * 31.0 + 9.0, along * 0.9)) * 0.4;
  var s = plain_surface(normalize(in.normal));
  var alpha = 0.0;
  switch (in.kind) {
    case 0u: {
      let shoulder = 0.68 + 0.42 * smoothstep(0.35, 0.80, abs(x));
      let grain = mix(1.0, smoothstep(0.18, 0.62, grit + strength * 0.42), near);
      alpha = strength * edge * shoulder * mix(0.55, 1.15, lines) * grain;
      s.albedo = vec3f(0.011, 0.0108, 0.0112);
      s.roughness = 0.52;
    }
    case 1u: {
      let ragged = smoothstep(0.62 - strength * 0.50, 0.80 - strength * 0.38, clumps * 0.75 + grit * 0.25 + (1.0 - abs(x)) * 0.16);
      alpha = ragged * smoothstep(1.0, 0.72, abs(x) + (clumps - 0.5) * 0.4) * min(strength * 1.3 + 0.1, 1.0);
      s.albedo = mix(vec3f(0.026, 0.017, 0.010), vec3f(0.066, 0.045, 0.027), grit) * mix(0.6, 1.2, clumps);
      s.normal = normalize(s.normal + in.across * x * -0.45 + vec3f(grit - 0.5, 0.0, clumps - 0.5) * 0.7);
      s.occlusion = 0.8;
      s.roughness = 0.95;
    }
    case 2u: {
      let bed = 1.0 - smoothstep(0.45, 0.72, abs(x) + (clumps - 0.5) * 0.18);
      let berm = band(abs(x) + (grit - 0.5) * 0.12, 0.62, 0.92, 0.10);
      alpha = max(bed * 0.86, berm * 0.75) * strength;
      s.albedo = mix(vec3f(0.40, 0.35, 0.28), vec3f(0.105, 0.085, 0.062), bed) * mix(0.65, 1.25, grit);
      s.normal = normalize(s.normal + in.across * sign(x) * (berm * 0.9 - smoothstep(0.35, 0.65, abs(x)) * bed * 1.4) + vec3f(grit - 0.5, 0.0, clumps - 0.5) * 0.8);
      s.occlusion = mix(1.0, 0.6, bed);
      s.roughness = 0.95;
    }
    default: {
      alpha = strength * edge * smoothstep(0.30, 0.72, clumps * 0.6 + lines * 0.25 + grit * 0.25 * near + strength * 0.18) * 0.8;
      s.albedo = mix(vec3f(0.150, 0.115, 0.075), vec3f(0.24, 0.20, 0.145), grit);
      s.roughness = 0.97;
    }
  }
  alpha = clamp(alpha, 0.0, 1.0);
  if (alpha < 0.01) { discard; }
  s.coat_normal = normalize(in.normal);
  return vec4f(haze(shade(s, in.world, in.clip.xy), in.world) * alpha, alpha);
}
