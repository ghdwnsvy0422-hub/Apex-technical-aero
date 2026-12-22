#include "forms.h"

struct Fitting {
  float x, y, size, colour;
  uint32_t kind;
};

namespace {

enum Kind : uint32_t { kButtonCap = 0, kKnob = 1, kEncoder = 2, kLight = 3, kDisplay = 4 };

const V3 kWrist{0.148f, -0.050f, 0.057f};
const V3 kGripTop{0.112f, 0.050f, 0.000f}, kGripMiddle{0.123f, 0.004f, 0.000f}, kGripEnd{0.117f, -0.055f, 0.002f};
constexpr float kFaceZ = 0.0105f;

thread_local float g_length = 0.26f;
thread_local bool g_fore = false;

V3 folded(V3 p) { return {std::fabs(p.x), p.y, p.z}; }

float plate_field(V3 p) {
  V3 q = folded(p);
  float middle = box_distance(q, {0, -0.002f, 0}, {0.084f, 0.068f, kFaceZ}, 0.0075f);
  float corner = (q.x - 0.055f) * 0.55f + (-q.y - 0.052f) * 0.84f - 0.016f;
  middle = smooth_max(middle, corner, 0.010f);
  float shoulder = capsule_distance({q.x, q.y, q.z * 1.45f}, {0.050f, 0.050f, 0}, {0.104f, 0.053f, 0}, 0.0165f, 0.0165f) * 0.80f;
  float d = smooth_min(middle, shoulder, 0.012f);
  d = smooth_max(d, std::fabs(q.z) - kFaceZ, 0.0035f);
  float pocket = box_distance(p, {0, 0.019f, kFaceZ}, {0.0535f, 0.0315f, 0.0022f}, 0.002f);
  return smooth_max(d, -pocket, 0.0012f);
}

float hull_field(V3 p) {
  V3 q = folded(p);
  float back = box_distance(q, {0, -0.004f, -0.0205f}, {0.070f, 0.050f, 0.0130f}, 0.011f);
  float hub = std::sqrt(q.x * q.x + q.y * q.y) - 0.030f;
  hub = smooth_max(hub, std::fabs(q.z + 0.045f) - 0.022f, 0.006f);
  return smooth_min(back, hub, 0.010f);
}

float grip_line(V3 q, float wide, float deep) {
  V3 s{q.x, q.y, q.z * wide / deep};
  float upper = capsule_distance(s, kGripTop, kGripMiddle, wide * 1.02f, wide);
  float lower = capsule_distance(s, kGripMiddle, kGripEnd, wide, wide * 1.10f);
  return smooth_min(upper, lower, 0.012f);
}

float grip_field(V3 p) {
  V3 q = folded(p);
  float d = grip_line(q, 0.0150f, 0.0172f);
  float finger = std::sin((q.y + 0.004f) * kTau / 0.0215f) * 0.0011f * smooth(0.004f, -0.008f, q.z);
  float bridge = capsule_distance(q, {0.080f, 0.051f, 0}, kGripTop, 0.0135f, 0.0150f);
  return smooth_min(d - finger, bridge, 0.010f);
}

float paddle_field(V3 p) {
  V3 q = folded(p);
  auto blade = [&](V3 middle, float wide, float tall, float sweep) {
    V3 r = q - middle;
    r.z += r.x * sweep + r.x * r.x * 2.2f;
    return box_distance(r, {0, 0, 0}, {wide, tall, 0.0017f}, 0.0016f);
  };
  float shift = blade({0.077f, 0.026f, -0.030f}, 0.030f, 0.022f, -0.10f);
  float clutch = blade({0.074f, -0.030f, -0.034f}, 0.026f, 0.018f, -0.16f);
  float stem = capsule_distance(q, {0.030f, 0.020f, -0.030f}, {0.060f, 0.024f, -0.031f}, 0.0042f, 0.0036f);
  float lower = capsule_distance(q, {0.030f, -0.024f, -0.032f}, {0.058f, -0.030f, -0.034f}, 0.0042f, 0.0036f);
  return std::fmin(smooth_min(shift, stem, 0.005f), smooth_min(clutch, lower, 0.005f));
}

struct Finger {
  V3 root, knuckle, middle, end, tip;
  float thick;
};

const Finger kFingers[4] = {
    {{0.146f, -0.034f, 0.058f}, {0.1530f, 0.0400f, 0.0080f}, {0.1430f, 0.0440f, -0.0220f}, {0.1150f, 0.0410f, -0.0280f}, {0.0985f, 0.0360f, -0.0170f}, 0.0100f},
    {{0.150f, -0.042f, 0.055f}, {0.1610f, 0.0205f, 0.0005f}, {0.1490f, 0.0225f, -0.0260f}, {0.1210f, 0.0200f, -0.0310f}, {0.1020f, 0.0160f, -0.0200f}, 0.0104f},
    {{0.151f, -0.050f, 0.051f}, {0.1620f, 0.0000f, -0.0030f}, {0.1500f, 0.0005f, -0.0260f}, {0.1230f, -0.0015f, -0.0300f}, {0.1040f, -0.0040f, -0.0190f}, 0.0100f},
    {{0.149f, -0.058f, 0.046f}, {0.1580f, -0.0200f, -0.0010f}, {0.1470f, -0.0200f, -0.0230f}, {0.1220f, -0.0220f, -0.0260f}, {0.1055f, -0.0235f, -0.0160f}, 0.0090f},
};

float hand_field(V3 p) {
  V3 q = folded(p);
  float away = length(q - V3{0.138f, 0.000f, 0.020f});
  if (away > 0.190f) return away - 0.150f;
  float d = 1.0f;
  for (const Finger& f : kFingers) d = smooth_min(d, capsule_distance(q, f.root, f.knuckle, 0.0150f, f.thick * 1.24f), 0.012f);
  float palm = ellipsoid_distance(q, {0.1500f, -0.012f, 0.0270f}, {0.0170f, 0.042f, 0.030f});
  d = smooth_min(d, palm, 0.014f);
  for (const Finger& f : kFingers) {
    float a = capsule_distance(q, f.knuckle, f.middle, f.thick * 1.16f, f.thick * 1.04f);
    float b = capsule_distance(q, f.middle, f.end, f.thick * 1.02f, f.thick);
    float c = capsule_distance(q, f.end, f.tip, f.thick, f.thick * 0.90f);
    float crease = 0.0f;
    for (V3 joint : {f.middle, f.end}) {
      float s = length(q - joint);
      crease += 0.0009f * std::sin(s * 1500.0f) * smooth(0.013f, 0.004f, std::fabs(s - 0.005f));
    }
    float finger = smooth_min(smooth_min(a, b, 0.007f), c, 0.006f) + crease;
    d = smooth_min(d, finger, 0.0045f);
  }
  float heel = capsule_distance(q, {0.142f, -0.036f, 0.060f}, {0.1335f, 0.006f, 0.0490f}, 0.0175f, 0.0145f);
  float thumb = capsule_distance(q, {0.1335f, 0.006f, 0.0490f}, {0.1210f, 0.0350f, 0.0395f}, 0.0140f, 0.0118f);
  float tip = capsule_distance(q, {0.1210f, 0.0350f, 0.0395f}, {0.1030f, 0.0560f, 0.0285f}, 0.0118f, 0.0098f);
  float web = ellipsoid_distance(q, {0.1440f, 0.0230f, 0.0290f}, {0.0110f, 0.020f, 0.020f});
  thumb = smooth_min(smooth_min(heel, thumb, 0.010f), tip, 0.006f);
  float bend = length(q - V3{0.1210f, 0.0350f, 0.0395f});
  thumb += 0.0008f * std::sin(bend * 1500.0f) * smooth(0.013f, 0.004f, std::fabs(bend - 0.005f));
  d = smooth_min(d, smooth_min(thumb, web, 0.012f), 0.009f);
  d = smooth_min(d, length(q - kWrist) - 0.0300f, 0.014f);
  float wrinkle = std::sin(q.x * 310.0f + q.y * 140.0f + std::sin(q.z * 170.0f) * 1.6f) * std::sin(q.z * 210.0f - q.y * 120.0f);
  d += wrinkle * 0.00055f * smooth(0.020f, -0.030f, q.y);
  return std::fmax(d, -grip_line(q, 0.0140f, 0.0162f));
}

float hand_mask(V3 p) {
  V3 q = folded(p);
  V3 back = q - V3{0.1475f, -0.018f, 0.066f};
  V3 out = normalize(V3{0.10f, 0.42f, 0.90f});
  V3 along = normalize(V3{-0.12f, 0.90f, -0.42f});
  V3 across = cross(out, along);
  float u = std::fabs(dot(back, across)) / 0.0170f, v = std::fabs(dot(back, along)) / 0.0270f;
  float shape = std::pow(u * u * u + v * v * v, 1.0f / 3.0f);
  float patch = (1.0f - shape) * 0.018f;
  if (dot(back, out) < -0.020f) patch = -0.02f;
  return patch;
}

float cuff_field(V3 p) {
  float s = p.z + g_length, r = std::sqrt(p.x * p.x + p.y * p.y);
  float radius = mixf(0.0300f, 0.0372f, smooth(-0.004f, 0.056f, s));
  float strap = 0.0014f * smooth(0.0105f, 0.0088f, std::fabs(s - 0.018f));
  float crease = 0.0008f * std::sin(std::atan2(p.y, p.x) * 7.0f + s * 90.0f) * smooth(0.012f, 0.050f, s);
  float hem = 0.0010f * smooth(0.0035f, 0.0010f, std::fabs(s - 0.0525f));
  float shell = std::fabs(r - radius - strap - crease - hem + 0.0014f) - 0.0014f;
  shell = smooth_max(shell, s - 0.056f, 0.0022f);
  shell = smooth_max(shell, -0.002f - s, 0.0022f);
  return shell * 0.85f;
}

float cuff_mask(V3 p) { return 0.0052f - std::fabs(p.z + g_length - 0.0405f); }

float sleeve_field(V3 p) {
  float t = clampf(-p.z / g_length, 0.0f, 1.0f);
  float radius = g_fore ? mixf(0.0465f, 0.0295f, smooth(0.0f, 0.86f, t)) - 0.0050f * smooth(0.66f, 0.80f, t) - 0.0040f * smooth(0.84f, 1.0f, t) : mixf(0.0600f, 0.0470f, t);
  float a = std::atan2(p.y, p.x);
  float bulge = g_fore ? 0.0045f * std::sin(t * kPi) : 0.004f * std::sin(t * kPi);
  V3 end{0, 0, -g_length};
  float d = capsule_distance({p.x, p.y * 1.05f, p.z}, {0, 0, 0}, end, radius, radius);
  d = std::fmax(length(V3{p.x, p.y * 1.05f, p.z - clampf(p.z, -g_length, 0.0f)}) - radius - bulge, d - 0.02f);
  float near = g_fore ? smooth(0.42f, 0.0f, t) : smooth(0.55f, 1.0f, t);
  float hand = g_fore ? smooth(0.55f, 1.0f, t) : smooth(0.4f, 0.0f, t);
  float s = -p.z;
  float swirl = std::sin(s * 125.0f + 1.9f * std::sin(a + 0.6f) + 0.9f * std::sin(2.0f * a + s * 22.0f));
  float creases = swirl * std::fabs(swirl) * (0.0052f * near + 0.0034f * hand + 0.0012f);
  float drape = 0.0024f * std::sin(a * 3.0f + s * 31.0f + 1.4f * std::sin(s * 17.0f)) + 0.0009f * std::sin(a * 5.0f - s * 58.0f);
  float calm = g_fore ? smooth(0.84f, 0.68f, t) : 1.0f;
  return (d - (creases + drape) * calm) * 0.78f;
}

float sleeve_mask(V3 p) {
  float a = std::atan2(p.y, p.x);
  float r = std::sqrt(p.x * p.x + p.y * p.y);
  float s = std::fabs(std::sin((a - kPi * 0.5f) * 0.5f)) * 2.0f * r;
  return 0.0105f - s;
}

template <class Profile>
void turned(Mesh& mesh, V3 centre, int rows, int columns, float crease, uint32_t material, float name, Profile profile) {
  uint32_t first = mesh.vertex_count;
  {
    Part part(mesh, crease);
    grid(
        mesh, rows, columns,
        [&](float u, float v) {
          V3 p = profile(u * kTau, v);
          return centre + p;
        },
        [&](V3, float, float) { return material; });
  }
  for (uint32_t i = first; i < mesh.vertex_count; i++) mesh.vertices[i].uv.x = name;
}

template <int N>
void turned(Mesh& mesh, V3 centre, const V2 (&shape)[N], int rows, int columns, float crease, uint32_t material, float name) {
  turned(mesh, centre, rows, columns, crease, material, name, [&](float a, float v) {
    V2 q = polyline(shape, N, v);
    return V3{std::cos(a) * q.x, std::sin(a) * q.x, q.y};
  });
}

void add_button(Mesh& mesh, const Fitting& f) {
  V3 at{f.x, f.y, kFaceZ};
  float r = f.size;
  const V2 guard[] = {{r + 0.0017f, -0.001f}, {r + 0.0017f, 0.0026f}, {r + 0.0012f, 0.0031f}, {r + 0.0006f, 0.0031f}, {r + 0.0003f, 0.0026f}, {r + 0.0003f, -0.001f}};
  turned(mesh, at, guard, 20, 48, 28.0f, kMetal, 0);
  const V2 cap[] = {{r - 0.0002f, 0.0f}, {r - 0.0002f, 0.0042f}, {r - 0.0006f, 0.0051f}, {r - 0.0014f, 0.0054f}, {r * 0.55f, 0.0049f}, {0.0f, 0.0046f}};
  turned(mesh, at, cap, 30, 48, 34.0f, kButton, f.colour);
}

void add_knob(Mesh& mesh, const Fitting& f) {
  V3 at{f.x, f.y, kFaceZ};
  float r = f.size;
  const V2 skirt[] = {{r + 0.0008f, -0.001f}, {r + 0.0008f, 0.0016f}, {r + 0.0002f, 0.0022f}, {r - 0.0020f, 0.0024f}};
  turned(mesh, at, skirt, 12, 60, 28.0f, kMetal, 0);
  turned(mesh, at, 35, 144, 26.0f, kDial, f.colour, [&](float a, float v) {
    const V2 body[] = {{0.0f, 0.0f}, {r - 0.0012f, 0.0f}, {r - 0.0014f, 0.0100f}, {r - 0.0022f, 0.0114f}, {r * 0.62f, 0.0120f}, {0.0f, 0.0120f}};
    V2 q = polyline(body, 6, v);
    float ridge = std::fmax(std::cos(a * 24.0f), -0.35f) * 0.00055f * smooth(0.0008f, 0.0020f, q.y) * smooth(0.0116f, 0.0100f, q.y) * smooth(r * 0.75f, r * 0.85f, q.x);
    return V3{std::cos(a) * (q.x + ridge), std::sin(a) * (q.x + ridge), q.y};
  });
  uint32_t first = mesh.vertex_count;
  pebble(mesh, at + V3{0, r * 0.10f, 0.0126f}, {0.0021f, r * 0.78f, 0.0032f}, 7.0f, 18, kDial);
  for (uint32_t i = first; i < mesh.vertex_count; i++) mesh.vertices[i].uv = {-1.0f, 0.0f};
}

void add_encoder(Mesh& mesh, const Fitting& f) {
  V3 at{f.x, f.y, kFaceZ};
  float r = f.size;
  turned(mesh, at, 30, 160, 24.0f, kDial, f.colour, [&](float a, float v) {
    const V2 body[] = {{r + 0.0004f, -0.001f}, {r, 0.0008f}, {r, 0.0072f}, {r - 0.0010f, 0.0084f}, {r - 0.0032f, 0.0088f}, {r - 0.0040f, 0.0070f}, {0.0f, 0.0068f}};
    V2 q = polyline(body, 7, v);
    float tooth = (std::fmod(a / kTau * 16.0f, 1.0f) < 0.5f ? 0.0f : -0.0010f) * smooth(r - 0.0024f, r - 0.0012f, q.x) * smooth(0.0010f, 0.0016f, q.y);
    return V3{std::cos(a) * (q.x + tooth), std::sin(a) * (q.x + tooth), q.y};
  });
}

void add_light(Mesh& mesh, const Fitting& f) {
  uint32_t first = mesh.vertex_count;
  pebble(mesh, {f.x, f.y, kFaceZ + 0.0004f}, {f.size, f.size * 0.92f, 0.0017f}, 2.6f, 14, kLed);
  for (uint32_t i = first; i < mesh.vertex_count; i++) mesh.vertices[i].uv.x = f.colour;
}

void add_display(Mesh& mesh, const Fitting& f) {
  float w = f.size, h = f.colour, z = kFaceZ - 0.0012f;
  uint32_t base = mesh.vertex_count;
  for (int k = 0; k < 4; k++) {
    float u = float(k & 1), v = float(k >> 1);
    mesh.add({{f.x + (u * 2 - 1) * w, f.y + (1 - v * 2) * h, z}, {0, 0, 1}, {u, v}, kScreen});
  }
  mesh.triangle(base, base + 2, base + 1);
  mesh.triangle(base + 1, base + 2, base + 3);
}

void add_bolts(Mesh& mesh) {
  for (float side : {-1.0f, 1.0f}) {
    for (V2 at : {V2{0.0555f, 0.0640f}, V2{0.0840f, -0.0400f}, V2{0.0450f, -0.0640f}, V2{0.0570f, -0.0150f}}) {
      V3 p{side * at.x, at.y, kFaceZ};
      const V2 head[] = {{0.0022f, -0.0005f}, {0.0022f, 0.0008f}, {0.0017f, 0.0013f}, {0.0011f, 0.0013f}, {0.0010f, 0.0003f}, {0.0f, 0.0003f}};
      turned(mesh, p, head, 15, 24, 24.0f, kMetal, 0);
    }
  }
}

}

extern "C" void apex_wrist(float* point) {
  point[0] = kWrist.x;
  point[1] = kWrist.y;
  point[2] = kWrist.z;
}

extern "C" Mesh* apex_cockpit(uint32_t job, const Fitting* fittings, uint32_t count, float length) {
  Mesh* mesh = static_cast<Mesh*>(std::calloc(1, sizeof(Mesh)));
  const V3 low{-0.150f, -0.080f, -0.075f}, high{0.150f, 0.080f, 0.030f};
  if (job == 0) sculpt(*mesh, plate_field, nullptr, low, high, 0.0010f, kFace, 0, 1);
  if (job == 1) sculpt(*mesh, hull_field, nullptr, low, high, 0.0016f, kCarbon, 0, 1);
  if (job == 2) sculpt(*mesh, grip_field, nullptr, low, high, 0.0012f, kGrip, 0, 1);
  if (job == 3) sculpt(*mesh, paddle_field, nullptr, low, high, 0.0010f, kCarbon, 0, 1);
  if (job == 4 || job == 5) {
    float side = job == 4 ? -0.210f : 0.075f;
    sculpt(*mesh, hand_field, hand_mask, {side, -0.150f, -0.050f}, {side + 0.135f, 0.080f, 0.130f}, 0.0012f, kGlove, 0, 1);
  }
  if (job == 6) {
    for (uint32_t i = 0; i < count; i++) {
      const Fitting& f = fittings[i];
      if (f.kind == kButtonCap) add_button(*mesh, f);
      if (f.kind == kKnob) add_knob(*mesh, f);
      if (f.kind == kEncoder) add_encoder(*mesh, f);
      if (f.kind == kLight) add_light(*mesh, f);
      if (f.kind == kDisplay) add_display(*mesh, f);
    }
    add_bolts(*mesh);
  }
  if (job >= 7) {
    g_fore = job == 8;
    g_length = length;
    if (g_fore) sculpt(*mesh, cuff_field, cuff_mask, {-0.050f, -0.050f, -length - 0.010f}, {0.050f, 0.050f, -length + 0.064f}, 0.0012f, kGlove, 0, 1);
    sculpt(*mesh, sleeve_field, sleeve_mask, {-0.075f, -0.075f, -length - 0.070f}, {0.075f, 0.075f, 0.070f}, 0.0016f, kSleeve, 0, 1);
  }
  return mesh;
}
