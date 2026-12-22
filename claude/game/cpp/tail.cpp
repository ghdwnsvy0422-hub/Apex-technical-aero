#include "tail.h"

namespace {

constexpr float kStart = 1.300f;
constexpr float kEnd = 2.012f;

float half_width(float t) { return mixf(mixf(0.555f, 0.500f, smooth(0.0f, 0.5f, t)), 0.528f, smooth(0.62f, 1.0f, t)); }

float roof(float x, float t) {
  float share = std::fabs(x) / half_width(t);
  float corner = 1.0f - 0.34f * std::pow(smooth(0.66f, 1.0f, share), 1.6f);
  float keel = 1.0f - 0.24f * (1.0f - smooth(0.050f, 0.170f, std::fabs(x)));
  return 0.076f + 0.244f * std::pow(t, 1.45f) * corner * keel;
}

void build_diffuser(Mesh& mesh) {
  panel(mesh, 80, 56, 0.012f, kCarbon, [](float u, float v) {
    float x = (u - 0.5f) * 2.0f * half_width(v);
    return V3{x, roof(x, v), mixf(kStart, kEnd, v)};
  });
  panel(mesh, 8, 64, 0.005f, kCarbon, [](float u, float v) {
    float x = (v - 0.5f) * 2.0f * half_width(1.0f);
    float lean = u * u;
    return V3{x, roof(x, 1.0f) + 0.030f * u, kEnd + 0.002f + 0.012f * lean};
  });
  for (float side : {-1.0f, 1.0f}) {
    struct Strake {
      float x, flare, start, thickness, drop;
    };
    for (const Strake& s : {Strake{0.150f, 0.040f, 1.380f, 0.006f, 0.030f}, Strake{0.262f, 0.062f, 1.420f, 0.005f, 0.012f},
                            Strake{0.372f, 0.074f, 1.340f, 0.006f, 0.030f}}) {
      panel(mesh, 40, 20, s.thickness, kCarbon, [&](float u, float v) {
        float heel = 0.070f * (1.0f - v) * (1.0f - v);
        float z = mixf(s.start + heel * 0.6f, 2.034f - heel, u);
        float t = clampf((z - kStart) / (kEnd - kStart), 0, 1);
        float x = s.x + s.flare * std::pow(u, 2.2f) + 0.012f * std::sin(v * kPi) * u;
        float high = roof(x, t), low = 0.052f + s.drop * u * u + 0.050f * std::pow(u, 5.0f);
        return V3{side * x, mixf(std::fmin(low, high - 0.002f), high, v), z};
      });
    }
    panel(mesh, 44, 24, 0.007f, kCarbon, [&](float u, float v) {
      float heel = 0.045f * (1.0f - v) * (1.0f - v);
      float z = mixf(1.310f, 2.040f - heel, u);
      float t = clampf((z - kStart) / (kEnd - kStart), 0, 1);
      float curl = 0.040f * std::pow(1.0f - v, 3.0f) * smooth(0.15f, 0.6f, u);
      float x = half_width(t) + curl;
      float high = roof(half_width(t), t) + 0.030f * smooth(0.7f, 1.0f, u) * smooth(0.6f, 1.0f, v);
      return V3{side * x, mixf(0.050f + 0.018f * u * u, std::fmax(high, 0.074f), v), z};
    });
    for (int i = 0; i < 3; i++) {
      wing(mesh, 10, 0.07f, 0.10f, kCarbon, kCarbon, [&](float v, V3& lead, float& chord, float& pitch) {
        lead = {side * mixf(0.516f, 0.572f - 0.008f * float(i), v), 0.122f + 0.050f * float(i) + 0.012f * v * v, 1.868f + 0.012f * float(i)};
        chord = 0.140f - 0.030f * v;
        pitch = 0.42f;
      });
    }
    panel(mesh, 18, 14, 0.004f, kCarbon, [&](float u, float v) {
      float z = mixf(1.862f, 2.008f, u);
      return V3{side * (0.572f - 0.010f * v), mixf(0.104f + 0.030f * u, 0.262f + 0.018f * u, v), z};
    });
    V3 stay[2] = {{side * 0.196f, roof(0.196f, 0.90f) + 0.004f, 1.935f}, {side * 0.052f, 0.352f, 1.930f}};
    tube(mesh, stay, 2, 0.012f, 0.004f, {0, 0, 1}, kCarbon, 1, 12);
  }
}

void build_crash_structure(Mesh& mesh) {
  auto still = [](V3 p) { return p; };
  auto dress = [](uint32_t material) { return [material](V3, float, float) { return material; }; };
  static const Section cone[] = {{1.820f, 0, 0.376f, 0.090f, 0.062f, 0.076f, 2.8f, 2.8f, 0},
                                 {1.960f, 0, 0.368f, 0.072f, 0.054f, 0.062f, 3.0f, 3.0f, 0},
                                 {2.100f, 0, 0.360f, 0.058f, 0.048f, 0.052f, 3.4f, 3.4f, 0},
                                 {2.236f, 0, 0.354f, 0.050f, 0.046f, 0.049f, 3.8f, 3.8f, 0}};
  loft(mesh, cone, 4, 40, 56, 60.0f, still, dress(kCarbon), kCarbon, kCarbon);
  static const Section collar[] = {{2.030f, 0, 0.364f, 0.0665f, 0.0535f, 0.0595f, 3.2f, 3.2f, 0},
                                   {2.046f, 0, 0.3635f, 0.0655f, 0.0530f, 0.0585f, 3.2f, 3.2f, 0}};
  loft(mesh, collar, 2, 2, 56, 40.0f, still, dress(kMetal), kMetal, kMetal);
  for (float side : {-1.0f, 1.0f}) {
    for (float y : {0.336f, 0.392f}) bolt(mesh, {side * 0.0655f, y, 2.012f}, {side, 0, 0}, 0.0055f, 0.004f, kMetal);
    bolt(mesh, {side * 0.030f, 0.4185f, 2.010f}, {0, 1, 0}, 0.0050f, 0.0035f, kMetal);
  }
  V3 loop[7] = {{-0.017f, 0.316f, 2.120f}, {-0.017f, 0.296f, 2.165f}, {-0.014f, 0.280f, 2.205f}, {0.0f, 0.274f, 2.220f},
                {0.014f, 0.280f, 2.205f},  {0.017f, 0.296f, 2.165f},  {0.017f, 0.316f, 2.120f}};
  tube(mesh, loop, 7, 0.0030f, 0.0080f, {0, 1, 0}, kAccent, 60, 12);
  V3 jack[2] = {{-0.062f, 0.318f, 2.075f}, {0.062f, 0.318f, 2.075f}};
  tube(mesh, jack, 2, 0.0085f, 0.0085f, {0, 1, 0}, kMetal, 1, 20);
}

void build_light(Mesh& mesh) {
  pebble(mesh, {0, 0.354f, 2.262f}, {0.0475f, 0.0555f, 0.034f}, 6.0f, 36, kDark);
  auto outline = [](float angle, float wide, float tall) {
    return V2{signed_power(std::cos(angle), 0.36f) * wide, signed_power(std::sin(angle), 0.36f) * tall};
  };
  {
    Part part(mesh, 40.0f);
    static const V2 ring[] = {{1.10f, 2.2935f}, {1.10f, 2.3010f}, {1.00f, 2.3010f}, {0.985f, 2.2950f}};
    grid(
        mesh, 12, 72,
        [&](float u, float v) {
          V2 at = polyline(ring, 4, v), edge = outline(-u * kTau, 0.0345f * at.x, 0.0420f * at.x);
          return V3{edge.x, 0.354f + edge.y, at.y};
        },
        [](V3, float, float) { return uint32_t(kHousing); });
  }
  Part lens(mesh, 60.0f);
  grid(
      mesh, 10, 72,
      [&](float u, float v) {
        V2 edge = outline(-u * kTau, 0.0342f * v, 0.0417f * v);
        return V3{edge.x, 0.354f + edge.y, 2.2985f - 0.0025f * v * v};
      },
      [](V3, float, float) { return uint32_t(kRainLight); });
}

void pipe(Mesh& mesh, V3 a, V3 b, float outer, float inner) {
  V3 along = normalize(b - a), wide{1, 0, 0}, tall = cross(along, wide);
  float lip = 0.0045f / length(b - a);
  const V2 line[] = {{0, outer}, {1.0f - lip * 5.0f, outer}, {1.0f - lip, outer + 0.0022f}, {1, outer + 0.0012f}, {1, inner}, {0.05f, inner * 0.94f}};
  for (int part = 0; part < 5; part++) {
    Part piece(mesh, 50.0f);
    grid(
        mesh, part == 0 || part == 4 ? 14 : 2, 56,
        [&](float u, float v) {
          V2 from = line[part], to = line[part + 1];
          float r = mixf(from.y, to.y, v), angle = -u * kTau;
          return mix(a, b, mixf(from.x, to.x, v)) + wide * (std::cos(angle) * r) + tall * (std::sin(angle) * r);
        },
        [&](V3, float, float) { return uint32_t(part == 4 ? kDark : kMetal); });
  }
}

void build_exhaust(Mesh& mesh) {
  pipe(mesh, {0, 0.470f, 1.440f}, {0, 0.500f, 1.980f}, 0.054f, 0.0505f);
  pipe(mesh, {0, 0.4892f, 1.786f}, {0, 0.4901f, 1.802f}, 0.0575f, 0.0540f);
  bolt(mesh, {0.0600f, 0.490f, 1.794f}, {0, 1, 0}, 0.0045f, 0.0110f, kMetal);
  for (float side : {-1.0f, 1.0f}) {
    pipe(mesh, {side * 0.072f, 0.446f, 1.540f}, {side * 0.070f, 0.468f, 1.930f}, 0.017f, 0.0145f);
    strut(mesh, {side * 0.040f, 0.452f, 1.880f}, {side * 0.034f, 0.418f, 1.872f}, 0.010f, 0.0030f, kMetal);
    strut(mesh, {side * 0.056f, 0.482f, 1.794f}, {side * 0.080f, 0.420f, 1.780f}, 0.008f, 0.0030f, kMetal);
  }
}

}

void build_tail(Mesh& mesh) {
  build_diffuser(mesh);
  build_crash_structure(mesh);
  build_light(mesh);
  build_exhaust(mesh);
}
