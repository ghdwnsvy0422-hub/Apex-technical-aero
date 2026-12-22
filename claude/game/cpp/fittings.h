#pragma once
#include "forms.h"

inline float floor_half_width(float z) {
  float w = mixf(0.330f, 0.700f, smooth(-1.10f, -0.62f, z));
  w = mixf(w, 0.725f, smooth(-0.5f, 0.4f, z));
  return mixf(w, 0.555f, smooth(1.02f, 1.20f, z));
}

void build_fittings(Mesh& mesh);
