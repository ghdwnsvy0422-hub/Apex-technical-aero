struct Face {
  forward: vec4f,
  right: vec4f,
  down: vec4f,
  params: vec4f,
}

@group(0) @binding(0) var<uniform> face: Face;
@group(0) @binding(1) var smooth_sampler: sampler;
@group(0) @binding(2) var source_map: texture_2d<f32>;
@group(0) @binding(3) var source_cube: texture_cube<f32>;

struct Screen {
  @builtin(position) clip: vec4f,
  @location(0) st: vec2f,
}

@vertex fn cube_vertex(@builtin(vertex_index) index: u32) -> Screen {
  let uv = vec2f(f32((index << 1u) & 2u), f32(index & 2u));
  return Screen(vec4f(uv * 2.0 - 1.0, 0.0, 1.0), vec2f(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0));
}

fn direction_of(st: vec2f) -> vec3f {
  return normalize(face.forward.xyz + face.right.xyz * st.x + face.down.xyz * st.y);
}

@fragment fn from_map(in: Screen) -> @location(0) vec4f {
  let d = direction_of(in.st);
  let angle = atan2(d.x, -d.z) + face.params.x;
  let up = max(d.y, 0.002);
  let uv = vec2f(fract(angle / 6.2831853 + 0.5), acos(up) / 3.14159265);
  let sky = min(textureSampleLevel(source_map, smooth_sampler, uv, 0.0).rgb, vec3f(45.0));
  let ground = face.params.yzw;
  return vec4f(mix(sky, ground, smoothstep(0.0, -0.03, d.y)), 1.0);
}

@fragment fn shrink_cube(in: Screen) -> @location(0) vec4f {
  let texel = 1.0 / face.params.x;
  var total = vec3f(0.0);
  for (var i = 0; i < 4; i++) {
    let o = vec2f(f32(i & 1) - 0.5, f32(i >> 1) - 0.5) * texel * 2.0;
    total += textureSampleLevel(source_cube, smooth_sampler, direction_of(in.st + o), 0.0).rgb;
  }
  return vec4f(total * 0.25, 1.0);
}

@fragment fn soften_cube(in: Screen) -> @location(0) vec4f {
  let n = direction_of(in.st);
  let roughness = face.params.x;
  if (roughness < 0.01) {
    return vec4f(textureSampleLevel(source_cube, smooth_sampler, n, 0.0).rgb, 1.0);
  }
  let a = roughness * roughness;
  let up = select(vec3f(0.0, 1.0, 0.0), vec3f(1.0, 0.0, 0.0), abs(n.y) > 0.9);
  let t = normalize(cross(up, n));
  let b = cross(n, t);
  let count = i32(face.params.z);
  var total = vec3f(0.0);
  var weight = 0.0;
  let texel_angle = 4.0 * 3.14159265 / (6.0 * face.params.y * face.params.y);
  for (var i = 0; i < count; i++) {
    let u = (f32(i) + 0.5) / f32(count);
    let phi = f32(i) * 2.399963;
    let c = sqrt((1.0 - u) / (1.0 + (a * a - 1.0) * u));
    let s = sqrt(1.0 - c * c);
    let h = t * (s * cos(phi)) + b * (s * sin(phi)) + n * c;
    let l = 2.0 * dot(n, h) * h - n;
    let nl = dot(n, l);
    if (nl <= 0.0) { continue; }
    let d = c * c * (a * a - 1.0) + 1.0;
    let pdf = a * a / (3.14159265 * d * d) * 0.25;
    let sample_angle = 1.0 / (f32(count) * pdf + 1e-5);
    let level = max(0.5 * log2(sample_angle / texel_angle) + 0.6, 0.0);
    total += textureSampleLevel(source_cube, smooth_sampler, l, level).rgb * nl;
    weight += nl;
  }
  return vec4f(total / max(weight, 1e-4), 1.0);
}
