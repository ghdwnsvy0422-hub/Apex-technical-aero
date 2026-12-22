#include "sdf.h"
#include "shape.h"

Shape g_shape{1, 0, 0, 0, 1, 1, 0, 0, 0.05f, 0.06f, 1, 0, 1, 1, 2, 0, 1, 1, 0, 0, 1, 1, 0.78f, 0, 0, 0.5f, 0, 0};

namespace {

constexpr Station kTubBase[] = {
    {-2.800f, 0, 0.030f, 0.262f, 0.248f, 0.234f, 2.2f, 2.2f}, {-2.792f, 0, 0.066f, 0.279f, 0.248f, 0.216f, 2.3f, 2.2f},
    {-2.765f, 0, 0.096f, 0.297f, 0.250f, 0.203f, 2.5f, 2.3f}, {-2.700f, 0, 0.114f, 0.322f, 0.258f, 0.200f, 2.8f, 2.5f},
    {-2.500f, 0, 0.128f, 0.377f, 0.290f, 0.214f, 3.2f, 2.8f}, {-2.200f, 0, 0.144f, 0.458f, 0.350f, 0.246f, 3.6f, 2.9f},
    {-1.900f, 0, 0.164f, 0.538f, 0.410f, 0.272f, 3.9f, 2.7f}, {-1.600f, 0, 0.196f, 0.600f, 0.455f, 0.275f, 4.0f, 2.5f},
    {-1.300f, 0, 0.240f, 0.634f, 0.475f, 0.250f, 3.9f, 2.3f}, {-1.000f, 0, 0.288f, 0.650f, 0.475f, 0.205f, 3.6f, 2.3f},
    {-0.700f, 0, 0.326f, 0.652f, 0.465f, 0.150f, 3.4f, 2.4f}, {-0.300f, 0, 0.350f, 0.655f, 0.450f, 0.090f, 3.3f, 2.6f},
    {0.150f, 0, 0.352f, 0.670f, 0.430f, 0.070f, 3.0f, 2.8f},  {0.600f, 0, 0.318f, 0.630f, 0.390f, 0.070f, 2.6f, 2.8f},
    {1.050f, 0, 0.240f, 0.530f, 0.330f, 0.080f, 2.3f, 2.6f},  {1.450f, 0, 0.150f, 0.430f, 0.290f, 0.110f, 2.2f, 2.3f},
    {1.760f, 0, 0.088f, 0.365f, 0.280f, 0.165f, 2.2f, 2.2f},
};

constexpr Station kSpineBase[] = {
    {0.080f, 0, 0.122f, 0.962f, 0.860f, 0.752f, 2.5f, 2.3f}, {0.200f, 0, 0.138f, 0.970f, 0.850f, 0.690f, 2.3f, 2.2f},
    {0.420f, 0, 0.158f, 0.952f, 0.790f, 0.520f, 2.0f, 2.2f}, {0.700f, 0, 0.176f, 0.902f, 0.690f, 0.400f, 1.8f, 2.2f},
    {1.000f, 0, 0.180f, 0.818f, 0.580f, 0.300f, 1.7f, 2.2f}, {1.300f, 0, 0.162f, 0.712f, 0.480f, 0.240f, 1.7f, 2.2f},
    {1.600f, 0, 0.126f, 0.596f, 0.420f, 0.250f, 1.8f, 2.2f}, {1.850f, 0, 0.092f, 0.510f, 0.400f, 0.300f, 2.0f, 2.2f},
};

constexpr Station kPodBase[] = {
    {-0.400f, 0.500f, 0.196f, 0.598f, 0.520f, 0.440f, 3.6f, 3.0f}, {-0.340f, 0.500f, 0.206f, 0.604f, 0.516f, 0.424f, 3.4f, 2.8f},
    {-0.150f, 0.498f, 0.218f, 0.612f, 0.500f, 0.350f, 3.0f, 2.4f}, {0.150f, 0.484f, 0.228f, 0.606f, 0.460f, 0.210f, 2.7f, 2.1f},
    {0.500f, 0.440f, 0.234f, 0.560f, 0.390f, 0.110f, 2.5f, 2.0f},  {0.850f, 0.360f, 0.222f, 0.470f, 0.300f, 0.080f, 2.4f, 2.0f},
    {1.150f, 0.265f, 0.184f, 0.372f, 0.230f, 0.075f, 2.2f, 2.0f},  {1.450f, 0.170f, 0.120f, 0.285f, 0.190f, 0.090f, 2.1f, 2.0f},
};

constexpr Station kGearbox[] = {
    {1.300f, 0, 0.120f, 0.400f, 0.290f, 0.150f, 2.6f, 2.6f}, {1.700f, 0, 0.098f, 0.375f, 0.295f, 0.205f, 2.8f, 2.8f},
    {2.000f, 0, 0.072f, 0.368f, 0.305f, 0.245f, 3.0f, 3.0f}, {2.200f, 0, 0.056f, 0.362f, 0.310f, 0.262f, 3.2f, 3.2f},
};

template <int N>
constexpr int size_of(const Station (&)[N]) {
  return N;
}

Station g_tub[size_of(kTubBase)], g_spine[size_of(kSpineBase)], g_pod[size_of(kPodBase)];

void spread(Station& s, float width, float height) {
  s.hw *= width;
  s.top = s.belt + (s.top - s.belt) * height;
  s.bottom = s.belt + (s.bottom - s.belt) * height;
}

void raise(Station& s, float by) {
  s.top += by;
  s.belt += by;
  s.bottom += by;
}

void form(const Shape& shape) {
  g_shape = shape;
  for (int i = 0; i < size_of(kTubBase); i++) {
    Station s = kTubBase[i];
    float nose = 1.0f - smooth(-2.45f, -1.55f, s.z), tip = 1.0f - smooth(-2.80f, -2.05f, s.z);
    s.hw *= mixf(1.0f, shape.nose_width, nose);
    s.top_power += shape.nose_square * nose;
    s.bottom_power += shape.nose_square * nose;
    raise(s, shape.nose_lift * tip);
    s.z += shape.nose_short * tip;
    g_tub[i] = s;
  }
  for (int i = 0; i < size_of(kSpineBase); i++) {
    Station s = kSpineBase[i];
    float mouth = 1.0f - smooth(0.12f, 0.60f, s.z);
    float base = s.bottom + 0.050f;
    s.belt = mixf(s.belt, base, shape.airbox_point * mouth);
    s.top_power = mixf(s.top_power, 1.42f, shape.airbox_point * mouth);
    s.bottom_power = mixf(s.bottom_power, 3.2f, shape.airbox_point * mouth);
    s.hw *= mixf(shape.spine_width, shape.airbox_width * (1.0f + 0.22f * shape.airbox_point), mouth);
    s.bottom = s.top - (s.top - s.bottom) * mixf(1.0f, shape.airbox_height, mouth);
    s.belt = s.top - (s.top - s.belt) * mixf(1.0f, shape.airbox_height, mouth);
    g_spine[i] = s;
  }
  for (int i = 0; i < size_of(kPodBase); i++) {
    Station s = kPodBase[i];
    float mouth = 1.0f - smooth(-0.40f, 0.35f, s.z), tail = smooth(0.10f, 1.10f, s.z);
    float inner = s.cx - s.hw, outer = (s.cx + s.hw) * mixf(shape.pod_width, shape.pod_tail, tail);
    inner = mixf(inner, outer - s.hw * 2.0f * shape.inlet_width, mouth * 0.8f);
    s.cx = (inner + outer) * 0.5f;
    s.hw = (outer - inner) * 0.5f;
    spread(s, 1.0f, mixf(1.0f, shape.inlet_height, mouth));
    s.top_power += shape.inlet_square * mouth;
    s.bottom_power += shape.inlet_square * mouth;
    raise(s, shape.inlet_rise * mouth);
    float fall = shape.pod_drop * smooth(-0.25f, 0.55f, s.z) * (1.0f - 0.6f * smooth(0.95f, 1.45f, s.z));
    s.top -= fall;
    s.belt -= fall * 0.7f;
    s.bottom -= std::fmin(fall * 0.3f, s.bottom - 0.070f);
    g_pod[i] = s;
  }
}

V3 pod_point(V3 p) {
  float fade = 1.0f - smooth(-0.30f, 0.45f, p.z);
  float rise = clampf((p.y - 0.520f - g_shape.inlet_rise) / 0.080f, -1.4f, 1.4f);
  float out = clampf((std::fabs(p.x) - 0.480f) / 0.200f, -1.0f, 1.4f);
  return {p.x, p.y, p.z + (g_shape.lip * rise - g_shape.sweep * out) * fade};
}

struct Rail {
  V3 points[49];
};

V3 through(const V3* p, int n, float t) {
  float x = t * float(n - 1);
  int i = int(x);
  if (i > n - 2) i = n - 2;
  float f = x - float(i);
  V3 b = p[i], c = p[i + 1];
  V3 a = i > 0 ? p[i - 1] : b * 2 - c;
  V3 d = i < n - 2 ? p[i + 2] : c * 2 - b;
  V3 m0 = (c - a) * 0.5f, m1 = (d - b) * 0.5f;
  float f2 = f * f, f3 = f2 * f;
  return b * (2 * f3 - 3 * f2 + 1) + m0 * (f3 - 2 * f2 + f) + c * (-2 * f3 + 3 * f2) + m1 * (f3 - f2);
}

Rail make_rail(const V3* p, int n) {
  Rail rail;
  for (int i = 0; i < 49; i++) rail.points[i] = through(p, n, float(i) / 48.0f);
  return rail;
}

float rail_distance(const Rail& rail, V3 p, float wide, float tall) {
  float best = 1e30f;
  V3 closest{0, 0, 0};
  for (int i = 0; i < 48; i++) {
    V3 a = rail.points[i], ab = rail.points[i + 1] - a;
    float t = clampf(dot(p - a, ab) / dot(ab, ab), 0.0f, 1.0f);
    V3 q = p - a - ab * t;
    float d = dot(q, q);
    if (d < best) {
      best = d;
      closest = q;
    }
  }
  float reach = std::sqrt(best);
  float flat = std::sqrt(closest.x * closest.x + closest.z * closest.z);
  float ratio = std::sqrt(flat * flat / (wide * wide) + closest.y * closest.y / (tall * tall));
  return ratio < 1e-3f ? -tall : std::fmax(reach * (1.0f - 1.0f / ratio), -tall);
}

const Rail& halo_hoop() {
  static const V3 points[] = {{0.000f, 0.880f, -0.700f}, {0.090f, 0.881f, -0.675f}, {0.185f, 0.880f, -0.575f},
                              {0.252f, 0.874f, -0.410f}, {0.284f, 0.858f, -0.220f}, {0.292f, 0.826f, -0.040f},
                              {0.280f, 0.766f, 0.095f},  {0.250f, 0.680f, 0.170f}};
  static const Rail rail = make_rail(points, 8);
  return rail;
}

float halo_distance(V3 p) {
  V3 q{std::fabs(p.x), p.y, p.z};
  V3 off{std::fmax(q.x - 0.325f, 0.0f), std::fmax(std::fmax(0.58f - q.y, q.y - 0.91f), 0.0f),
         std::fmax(std::fmax(-1.03f - q.z, q.z - 0.21f), 0.0f)};
  float away = length(off);
  if (away > 0.06f) return away;
  float hoop = rail_distance(halo_hoop(), q, 0.0285f, 0.0215f);
  V3 s{q.x * 1.9f, q.y, q.z};
  float pillar = capsule_distance(s, {0, 0.60f, -0.985f}, {0, 0.876f, -0.715f}, 0.040f, 0.034f) * 0.62f;
  return smooth_min(hoop, pillar, 0.045f);
}


float cockpit_distance(V3 p) {
  float a = std::fabs(p.x) / 0.212f, b = (p.z + 0.405f) / 0.455f;
  float ratio = std::pow(std::pow(a, 2.7f) + std::pow(std::fabs(b), 2.7f), 1.0f / 2.7f);
  float reach = std::sqrt(p.x * p.x + (p.z + 0.405f) * (p.z + 0.405f));
  float side = ratio < 1e-3f ? -0.2f : std::fmax(reach * (1.0f - 1.0f / ratio), -0.2f);
  return std::fmax(side, 0.225f - p.y);
}

float airbox_distance(V3 p) {
  float z = p.z + (p.y - 0.860f) * 0.30f;
  float shell = loft_distance(g_spine, size_of(g_spine), {p.x, p.y, std::fmax(z, 0.080f)}, 0.015f);
  float strut = 0.005f - std::fabs(p.x);
  return std::fmax(std::fmax(shell, z - 0.33f), strut);
}

float airbox_shell(V3 p) {
  float z = p.z + (p.y - 0.860f) * 0.30f * (1.0f - smooth(0.10f, 0.50f, p.z));
  float shell = loft_distance(g_spine, size_of(g_spine), {p.x, p.y, std::fmax(z, 0.080f)});
  return smooth_max(shell, 0.080f - z, 0.026f);
}

float horn_shell(V3 p) {
  V3 q{std::fabs(p.x), p.y, p.z};
  float d = capsule_distance(q, {0.158f, 0.818f, 0.150f}, {0.120f, 0.800f, 0.620f}, 0.040f, 0.030f);
  return smooth_max(d, 0.140f - p.z, 0.014f);
}

float horn_hole(V3 p) {
  V3 q{std::fabs(p.x), p.y, p.z};
  return capsule_distance(q, {0.160f, 0.818f, 0.050f}, {0.146f, 0.812f, 0.300f}, 0.028f, 0.026f);
}

float slide_distance(V3 p) {
  Station s = station_at(g_pod, size_of(g_pod), p.z);
  float fade = smooth(-0.22f, 0.25f, p.z) * (1.0f - smooth(0.85f, 1.30f, p.z));
  float dx = std::fabs(p.x) - (s.cx + s.hw * 0.16f), dy = p.y - (s.top + 0.110f - g_shape.slide * fade);
  return std::sqrt(dx * dx + dy * dy) - 0.110f;
}

float exit_distance(V3 p) {
  float shell = loft_distance(g_spine, size_of(g_spine), {p.x, p.y, std::fmin(p.z, 1.850f)}, 0.012f);
  return std::fmax(shell, 1.62f - p.z);
}

float undercut_distance(V3 p) {
  float x = std::fabs(p.x);
  float lift = mixf(0.225f, 0.10f, smooth(-0.35f, 0.75f, p.z));
  float push = mixf(0.600f, 0.760f, smooth(-0.30f, 0.90f, p.z)) * g_shape.pod_width;
  float a = (x - push) / (0.255f * g_shape.undercut), b = (p.y - lift) / (0.185f * mixf(1.0f, g_shape.undercut, 0.6f));
  float r = std::sqrt(a * a + b * b);
  float roof = mixf(g_pod[0].bottom + 0.006f, 0.700f, smooth(-0.34f, 0.12f, p.z));
  return std::fmax((r - 1.0f) * 0.185f * g_shape.undercut, p.y - roof) + 0.20f * smooth(g_shape.undercut_end - 0.30f, g_shape.undercut_end + 0.30f, p.z);
}

float inlet_distance(V3 p) {
  V3 q = pod_point(p);
  float shell = loft_distance(g_pod, size_of(g_pod), {q.x, q.y, std::fmax(q.z, -0.400f)}, 0.017f);
  float wall = 0.020f - loft_distance(g_tub, size_of(g_tub), p);
  if (p.z > -0.36f) wall = std::fmax(wall, 0.020f - undercut_distance(p));
  if (g_shape.slide > 0.0f) wall = std::fmax(wall, 0.022f - slide_distance(p));
  return smooth_max(std::fmax(shell, std::fmax(q.z + 0.02f, -0.60f - q.z)), wall, 0.020f);
}

float bodywork(V3 p) {
  float tub = loft_distance(g_tub, size_of(g_tub), p);
  float d = tub;
  if (p.z > -0.20f) {
    float spine = p.z < 0.60f ? airbox_shell(p) : loft_distance(g_spine, size_of(g_spine), p);
    if (g_shape.horns > 0.5f && p.z < 0.80f) spine = smooth_min(spine, horn_shell(p), 0.035f);
    d = smooth_min(d, spine, 0.130f);
  }
  if (p.z > -0.95f && p.z < 1.85f) {
    V3 q = pod_point(p);
    float pod = loft_distance(g_pod, size_of(g_pod), {q.x, q.y, std::fmax(q.z, -0.400f)});
    pod = smooth_max(pod, -0.400f - q.z, 0.034f);
    pod = smooth_max(pod, -undercut_distance(p), 0.060f);
    if (g_shape.slide > 0.0f && p.z > -0.3f && p.z < 1.4f) pod = smooth_max(pod, -slide_distance(p), 0.050f);
    d = smooth_min(d, pod, mixf(0.045f, 0.110f, smooth(-0.40f, 0.30f, p.z)));
  }
  if (p.z > 1.0f) d = smooth_min(d, loft_distance(kGearbox, size_of(kGearbox), p), 0.050f);
  return d;
}

const V3 kHead{0.0f, 0.735f, -0.180f};

}

float body_field(V3 p) {
  float d = bodywork(p);
  if (p.z > -1.1f && p.z < 0.3f) d = smooth_max(d, -cockpit_distance(p), 0.020f);
  if (p.y > 0.45f && p.z > -1.2f && p.z < 0.4f) d = smooth_min(d, halo_distance(p), 0.050f);
  if (p.z < 0.3f && p.z > -0.9f) d = smooth_max(d, -inlet_distance(p), 0.020f);
  if (p.z > -0.2f && p.z < 0.6f) d = smooth_max(d, g_shape.horns > 0.5f ? -std::fmin(airbox_distance(p), horn_hole(p)) : -airbox_distance(p), 0.016f);
  if (p.z > 1.4f) {
    float hole = exit_distance(p);
    float keep = loft_distance(kGearbox, size_of(kGearbox), p);
    d = smooth_max(d, -std::fmax(hole, 0.012f - keep), 0.008f);
  }
  return d;
}

float body_mask(V3 p) {
  float inside = std::fmin(std::fmax(inlet_distance(p), -0.385f - pod_point(p).z), std::fmax(airbox_distance(p), 0.095f - p.z - (p.y - 0.860f) * 0.30f));
  if (g_shape.horns > 0.5f) inside = std::fmin(inside, std::fmax(horn_hole(p), 0.150f - p.z));
  float hidden = 0.004f - inside;
  float pit = 0.004f - std::fmax(cockpit_distance(p), p.y - 0.640f);
  float tail = std::fmax(p.z - 1.85f + 0.02f, 0.004f - exit_distance(p));
  float skirt = mixf(0.235f, 0.120f, smooth(-0.55f, 0.45f, p.z)) - p.y;
  if (p.z < -0.75f) skirt = -1.0f;
  if (p.z > 1.30f) skirt = 0.215f - p.y;
  return std::fmax(std::fmax(hidden, pit), std::fmax(tail, skirt));
}

float helmet_field(V3 p) {
  V3 q = p - kHead;
  q.x = std::fabs(q.x);
  float shell = ellipsoid_distance(q, {0, 0.012f, 0.012f}, {0.116f, 0.128f, 0.142f});
  float jaw = ellipsoid_distance(q, {0, -0.062f, -0.058f}, {0.094f, 0.068f, 0.098f});
  float neck = ellipsoid_distance(q, {0, -0.090f, 0.030f}, {0.096f, 0.062f, 0.098f});
  float d = smooth_min(smooth_min(shell, jaw, 0.060f), neck, 0.050f);
  float lip = ellipsoid_distance(q, {0, 0.108f, 0.105f}, {0.070f, 0.010f, 0.062f});
  d = smooth_min(d, lip, 0.030f);
  float vent = capsule_distance(q, {0.024f, -0.072f, -0.170f}, {0.052f, -0.066f, -0.150f}, 0.007f, 0.007f);
  float crown = capsule_distance(q, {0.030f, 0.118f, -0.085f}, {0.030f, 0.140f, -0.020f}, 0.007f, 0.005f);
  return smooth_max(d, -std::fmin(vent, crown), 0.004f);
}

float helmet_mask(V3 p) {
  V3 q = p - kHead;
  float tall = 0.041f - 0.016f * smooth(-0.075f, 0.020f, q.z);
  return -smooth_max(std::fabs(q.y - 0.012f - q.z * 0.06f) - tall, q.z - 0.016f, 0.014f);
}

float driver_field(V3 p) {
  V3 q{std::fabs(p.x), p.y, p.z};
  float chest = ellipsoid_distance(q, {0, 0.440f, -0.140f}, {0.190f, 0.165f, 0.120f});
  float shoulder = ellipsoid_distance(q, {0.165f, 0.520f, -0.130f}, {0.072f, 0.070f, 0.082f});
  float upper = capsule_distance(q, {0.180f, 0.510f, -0.150f}, {0.200f, 0.440f, -0.345f}, 0.053f, 0.044f);
  float lower = capsule_distance(q, {0.200f, 0.440f, -0.345f}, {0.150f, 0.545f, -0.540f}, 0.044f, 0.031f);
  float collar = capsule_distance(q, {0.0f, 0.590f, -0.140f}, {0.075f, 0.585f, -0.150f}, 0.038f, 0.034f);
  float d = smooth_min(chest, shoulder, 0.060f);
  d = smooth_min(d, upper, 0.035f);
  d = smooth_min(d, lower, 0.020f);
  d = smooth_min(d, collar, 0.030f);
  float palm = ellipsoid_distance(q, {0.142f, 0.562f, -0.572f}, {0.024f, 0.042f, 0.036f});
  float hand = palm;
  for (int i = 0; i < 4; i++) {
    float y = 0.592f - 0.019f * float(i);
    float finger = capsule_distance(q, {0.150f, y, -0.596f}, {0.122f, y - 0.003f, -0.608f}, 0.0098f, 0.0092f);
    hand = smooth_min(hand, finger, 0.008f);
  }
  float thumb = capsule_distance(q, {0.140f, 0.596f, -0.560f}, {0.116f, 0.606f, -0.574f}, 0.0115f, 0.0095f);
  hand = smooth_min(hand, thumb, 0.010f);
  float fold = std::sin(q.z * 160.0f + q.y * 60.0f) * std::sin(q.x * 90.0f + q.y * 40.0f) * 0.0012f;
  return smooth_min(d + fold, hand, 0.012f);
}

float pod_middle(float z, float across) {
  Station s = station_at(g_pod, size_of(g_pod), z);
  return s.cx + s.hw * across;
}

extern "C" void apex_form(const Shape* shape) { form(*shape); }
