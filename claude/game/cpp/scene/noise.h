#pragma once
#include "../apex.h"

inline float lattice(int32_t x, int32_t y, uint32_t seed) {
  uint32_t h = uint32_t(x) * 374761393u ^ uint32_t(y) * 668265263u ^ seed * 2246822519u;
  h = (h ^ (h >> 13)) * 1274126177u;
  h = (h ^ (h >> 15)) * 2654435761u;
  return float((h ^ (h >> 16)) & 0xffffffu) / float(0xffffffu);
}

inline float field(float x, float y, uint32_t seed) {
  float fx = std::floor(x), fy = std::floor(y);
  float u = x - fx, v = y - fy;
  u = u * u * (3 - 2 * u);
  v = v * v * (3 - 2 * v);
  int32_t i = int32_t(fx), j = int32_t(fy);
  float top = mixf(lattice(i, j, seed), lattice(i + 1, j, seed), u);
  float bottom = mixf(lattice(i, j + 1, seed), lattice(i + 1, j + 1, seed), u);
  return mixf(top, bottom, v);
}

struct Dice {
  uint32_t state;
  float next() {
    state = state * 747796405u + 2891336453u;
    uint32_t w = ((state >> ((state >> 28) + 4)) ^ state) * 277803737u;
    return float(((w >> 22) ^ w) >> 8) / 16777216.0f;
  }
  float range(float a, float b) { return mixf(a, b, next()); }
};
