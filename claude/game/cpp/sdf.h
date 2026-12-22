#pragma once
#include "apex.h"

using Field = float (*)(V3);

struct Station {
  float z, cx, hw, top, belt, bottom, top_power, bottom_power;
};

inline float smooth_min(float a, float b, float k) {
  float h = clampf(k - std::fabs(a - b), 0.0f, k) / k;
  return std::fmin(a, b) - h * h * k * 0.25f;
}
inline float smooth_max(float a, float b, float k) { return -smooth_min(-a, -b, k); }

float curve(float a, float b, float c, float d, float ta, float tb, float tc, float td, float t);
Station station_at(const Station* s, int n, float z);
float loft_distance(const Station* s, int n, V3 p, float inset = 0.0f);
float box_distance(V3 p, V3 centre, V3 half, float round);
float ellipsoid_distance(V3 p, V3 centre, V3 radius);
float capsule_distance(V3 p, V3 a, V3 b, float ra, float rb);
V3 field_normal(Field field, V3 p, float step);
V3 drop_onto(Field field, V3 origin, V3 direction, float reach);
void sculpt(Mesh& mesh, Field field, Field mask, V3 low, V3 high, float cell, uint32_t material, int slab, int slabs);

float body_field(V3 p);
float body_mask(V3 p);
float pod_middle(float z, float across);
float driver_field(V3 p);
float helmet_field(V3 p);
float helmet_mask(V3 p);
