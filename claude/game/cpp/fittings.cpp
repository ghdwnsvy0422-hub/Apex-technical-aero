#include "fittings.h"

namespace {

void screw(Mesh& mesh, V3 at, V3 out, float radius) {
  bolt(mesh, at, out, radius, 0.0022f, kMetal);
  bolt(mesh, at + out * 0.0014f, out, radius * 0.52f, 0.0016f, kDark);
}

void build_floor_edge(Mesh& mesh, float side) {
  auto edge = [&](float z) { return floor_half_width(z) + 0.034f + 0.018f * smooth(-0.30f, 0.60f, z) - 0.030f * smooth(0.52f, 0.72f, z); };
  auto height = [](float z) { return 0.098f + 0.010f * std::sin((z + 0.40f) * 4.2f) + 0.018f * smooth(0.40f, 0.72f, z); };
  panel(mesh, 100, 10, 0.0055f, kCarbon, [&](float u, float v) {
    float z = mixf(-0.400f, 0.720f, u);
    float round = 1.0f - std::pow(std::fabs(u * 2.0f - 1.0f), 14.0f) * 0.55f;
    return V3{side * (edge(z) + 0.034f * (v - 0.35f) * round), height(z) + 0.016f * v * v, z};
  });
  for (int i = 0; i < 8; i++) {
    float z = -0.360f + 0.150f * float(i);
    V3 root{side * (floor_half_width(z) - 0.020f), 0.100f, z}, tip{side * (edge(z) + 0.004f), height(z) + 0.004f, z + 0.012f};
    V3 middle = mix(root, tip, 0.5f) + V3{0, 0.010f, 0};
    V3 path[3] = {root, middle, tip};
    tube(mesh, path, 3, 0.0110f, 0.0022f, {0, 0, 1}, kCarbon, 8, 12);
    screw(mesh, root + V3{side * -0.004f, 0.0035f, 0}, {0, 1, 0}, 0.0042f);
  }
  for (int i = 0; i < 4; i++) {
    float z = 0.200f + 0.130f * float(i);
    panel(mesh, 14, 8, 0.0035f, kCarbon, [&](float u, float v) {
      float reach = z + 0.105f * u;
      float x = floor_half_width(reach) - 0.060f - 0.040f * u + 0.010f * v;
      return V3{side * x, 0.090f + (0.012f + 0.034f * std::sin(clampf(u * 1.15f, 0, 1) * kPi * 0.5f)) * v, reach + 0.012f * v};
    });
  }
  for (int i = 0; i < 9; i++) {
    float z = -0.840f + 0.215f * float(i);
    screw(mesh, {side * (floor_half_width(z) - 0.060f), 0.0865f, z}, {0, 1, 0}, 0.0050f);
  }
  V3 stay[2] = {{side * 0.690f, 0.098f, 0.180f}, {side * 0.560f, 0.245f, 0.140f}};
  tube(mesh, stay, 2, 0.0038f, 0.0038f, {0, 0, 1}, kMetal, 1, 10);
  for (V3 end : {stay[0], stay[1]}) pebble(mesh, end, {0.007f, 0.007f, 0.007f}, 2.4f, 10, kMetal);
  pebble(mesh, {side * 0.600f, 0.104f, 0.985f}, {0.020f, 0.017f, 0.032f}, 2.8f, 16, kCarbon);
  bolt(mesh, {side * 0.608f, 0.106f, 1.014f}, {0, 0, 1}, 0.0070f, 0.0024f, kLens);
}

void build_front_fittings(Mesh& mesh, float side) {
  for (V2 at : {V2{-2.780f, 0.150f}, V2{-2.700f, 0.205f}, V2{-2.600f, 0.262f}, V2{-2.560f, 0.112f}, V2{-2.300f, 0.112f}}) {
    float u = (at.x + 2.902f) / 0.687f, v = (at.y - 0.078f) / 0.29f;
    float bow = 0.026f * std::sin(clampf(v, 0, 1) * kPi * 0.9f) * (0.35f + 0.65f * u) + 0.034f * u * u * (1.0f - 0.4f * v);
    screw(mesh, {side * (0.6292f + bow), at.y, at.x}, {side, 0, 0}, 0.0055f);
  }
  for (float x : {0.330f, 0.530f}) {
    float out = x / 0.625f, z = -2.664f + 0.140f * out * out * 0.62f;
    V3 a{side * x, 0.176f, z - 0.055f}, b{side * x, 0.238f, z + 0.030f};
    pebble(mesh, mix(a, b, 0.5f), {0.0055f, 0.024f, 0.052f}, 2.6f, 14, kCarbon);
  }
  V3 adjust{side * 0.150f, 0.262f, -2.560f};
  bolt(mesh, adjust, {0, 0.86f, -0.51f}, 0.0095f, 0.0055f, kMetal);
  bolt(mesh, adjust + V3{0, 0.0052f, -0.0031f}, {0, 0.86f, -0.51f}, 0.0050f, 0.0010f, kDark);
  for (int i = 0; i < 3; i++) {
    panel(mesh, 18, 8, 0.0035f, kCarbon, [&](float u, float v) {
      float z = mixf(-2.560f + 0.060f * i, -2.240f, u);
      float x = 0.700f + 0.052f * i + 0.030f * u * u;
      return V3{side * x, 0.112f + 0.016f * i * u + (0.016f + 0.012f * u) * v, z};
    });
  }
}

void build_rear_fittings(Mesh& mesh, float side) {
  for (V2 at : {V2{1.765f, 0.812f}, V2{1.890f, 0.962f}, V2{2.090f, 0.962f}, V2{2.190f, 0.962f}, V2{2.300f, 0.962f}, V2{2.300f, 0.800f}}) {
    screw(mesh, {side * 0.5680f, at.y, at.x}, {side, 0, 0}, 0.0055f);
  }
  for (int i = 0; i < 4; i++) {
    panel(mesh, 16, 6, 0.0032f, kCarbon, [&](float u, float v) {
      float y = 0.520f + 0.036f * float(i) + 0.020f * u;
      float x = mixf(0.476f, 0.562f, smooth(0.410f, 0.708f, y)) + 0.004f + 0.014f * v;
      return V3{side * x, y + 0.004f * v, mixf(2.020f + 0.014f * i, 2.150f + 0.016f * i, u)};
    });
  }
  V3 brace[2] = {{side * 0.076f, 0.560f, 1.820f}, {side * 0.030f, 0.440f, 1.905f}};
  tube(mesh, brace, 2, 0.0050f, 0.0030f, {0, 0, 1}, kCarbon, 1, 10);
}

}

void build_fittings(Mesh& mesh) {
  for (float side : {-1.0f, 1.0f}) {
    build_floor_edge(mesh, side);
    build_front_fittings(mesh, side);
    build_rear_fittings(mesh, side);
  }
}
