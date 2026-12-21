#include "sdf.h"

float curve(float a, float b, float c, float d, float ta, float tb, float tc, float td, float t) {
  float span = tc - tb;
  float x = (t - tb) / span;
  float slope = (c - b) / span;
  float before = tb > ta ? (b - a) / (tb - ta) : slope;
  float after = td > tc ? (d - c) / (td - tc) : slope;
  auto tame = [](float p, float q) { return p * q <= 0.0f ? 0.0f : 2.0f * p * q / (p + q); };
  float m0 = tb > ta ? mixf(tame(before, slope), (before + slope) * 0.5f, 0.35f) * span : slope * span;
  float m1 = td > tc ? mixf(tame(slope, after), (slope + after) * 0.5f, 0.35f) * span : slope * span;
  float x2 = x * x, x3 = x2 * x;
  return (2 * x3 - 3 * x2 + 1) * b + (x3 - 2 * x2 + x) * m0 + (-2 * x3 + 3 * x2) * c + (x3 - x2) * m1;
}

Station station_at(const Station* s, int n, float z) {
  z = clampf(z, s[0].z, s[n - 1].z);
  int i = 0;
  while (i < n - 2 && z > s[i + 1].z) i++;
  const Station& b = s[i];
  const Station& c = s[i + 1];
  const Station& a = s[i > 0 ? i - 1 : i];
  const Station& d = s[i < n - 2 ? i + 2 : i + 1];
  auto pick = [&](float Station::*m) { return curve(a.*m, b.*m, c.*m, d.*m, a.z, b.z, c.z, d.z, z); };
  return {z,
          pick(&Station::cx),
          pick(&Station::hw),
          pick(&Station::top),
          pick(&Station::belt),
          pick(&Station::bottom),
          pick(&Station::top_power),
          pick(&Station::bottom_power)};
}

float loft_distance(const Station* s, int n, V3 p, float inset) {
  float past = std::fmax(s[0].z - p.z, p.z - s[n - 1].z);
  if (past > 0.4f) return past;
  Station at = station_at(s, n, p.z);
  float dx = std::fabs(p.x) - at.cx, dy = p.y - at.belt;
  float height = std::fmax((dy > 0 ? at.top - at.belt : at.belt - at.bottom) - inset, 0.002f);
  float wide = std::fmax(at.hw - inset, 0.002f);
  float power = dy > 0 ? at.top_power : at.bottom_power;
  float a = std::fabs(dx) / wide, b = std::fabs(dy) / height;
  float reach = std::sqrt(dx * dx + dy * dy);
  float ratio = std::pow(std::pow(a, power) + std::pow(b, power), 1.0f / power);
  float d;
  if (ratio < 1e-3f) {
    d = -std::fmin(wide, height);
  } else {
    d = reach * (1.0f - 1.0f / ratio);
    d = std::fmax(d, -std::fmin(wide, height));
  }
  if (past <= 0.0f) return std::fmax(d, past);
  float out = std::fmax(d, 0.0f);
  return std::sqrt(out * out + past * past);
}

float box_distance(V3 p, V3 centre, V3 half, float round) {
  V3 q{std::fabs(p.x - centre.x) - half.x + round, std::fabs(p.y - centre.y) - half.y + round,
       std::fabs(p.z - centre.z) - half.z + round};
  V3 out{std::fmax(q.x, 0.0f), std::fmax(q.y, 0.0f), std::fmax(q.z, 0.0f)};
  return length(out) + std::fmin(std::fmax(q.x, std::fmax(q.y, q.z)), 0.0f) - round;
}

float ellipsoid_distance(V3 p, V3 centre, V3 radius) {
  V3 q = p - centre;
  V3 a{q.x / radius.x, q.y / radius.y, q.z / radius.z};
  V3 b{a.x / radius.x, a.y / radius.y, a.z / radius.z};
  float k0 = length(a), k1 = length(b);
  return k1 > 1e-6f ? k0 * (k0 - 1.0f) / k1 : -std::fmin(radius.x, std::fmin(radius.y, radius.z));
}

float capsule_distance(V3 p, V3 a, V3 b, float ra, float rb) {
  V3 ab = b - a;
  float t = clampf(dot(p - a, ab) / dot(ab, ab), 0.0f, 1.0f);
  return length(p - a - ab * t) - mixf(ra, rb, t);
}

V3 field_normal(Field field, V3 p, float h) {
  return V3{field({p.x + h, p.y, p.z}) - field({p.x - h, p.y, p.z}),
            field({p.x, p.y + h, p.z}) - field({p.x, p.y - h, p.z}),
            field({p.x, p.y, p.z + h}) - field({p.x, p.y, p.z - h})} *
         (0.5f / h);
}

V3 drop_onto(Field field, V3 origin, V3 direction, float reach) {
  float t = 0.0f;
  for (int i = 0; i < 220 && t < reach; i++) {
    float d = field(origin + direction * t);
    if (d < 0.0004f) break;
    t += std::fmax(d * 0.45f, 0.0004f);
  }
  return origin + direction * t;
}

void sculpt(Mesh& mesh, Field field, Field mask, V3 low, V3 high, float cell, uint32_t material, int slab, int slabs) {
  constexpr int kBlock = 8;
  constexpr int kNodes = kBlock + 2;
  constexpr int kCells = kBlock + 1;
  float size = cell * kBlock;
  int nx = int(std::ceil((high.x - low.x) / size)), ny = int(std::ceil((high.y - low.y) / size)),
      nz = int(std::ceil((high.z - low.z) / size));
  float reach = size * 0.866f * 2.6f;
  float* values = static_cast<float*>(std::malloc(sizeof(float) * kNodes * kNodes * kNodes));
  int32_t* names = static_cast<int32_t*>(std::malloc(sizeof(int32_t) * kCells * kCells * kCells));
  auto node = [](int i, int j, int k) { return (k * kNodes + j) * kNodes + i; };
  auto slot = [](int i, int j, int k) { return (k * kCells + j) * kCells + i; };
  for (int bz = slab; bz < nz; bz += slabs) {
    for (int by = 0; by < ny; by++) {
      for (int bx = 0; bx < nx; bx++) {
        V3 centre = low + V3{(bx + 0.5f) * size, (by + 0.5f) * size, (bz + 0.5f) * size};
        if (std::fabs(field(centre)) > reach) continue;
        int ox = bx * kBlock - 1, oy = by * kBlock - 1, oz = bz * kBlock - 1;
        auto place = [&](int i, int j, int k) {
          return low + V3{float(ox + i) * cell, float(oy + j) * cell, float(oz + k) * cell};
        };
        bool positive = false, negative = false;
        for (int k = 0; k < kNodes; k++) {
          for (int j = 0; j < kNodes; j++) {
            for (int i = 0; i < kNodes; i++) {
              float v = field(place(i, j, k));
              values[node(i, j, k)] = v;
              (v < 0.0f ? negative : positive) = true;
            }
          }
        }
        if (!positive || !negative) continue;
        for (int k = 0; k < kCells; k++) {
          for (int j = 0; j < kCells; j++) {
            for (int i = 0; i < kCells; i++) {
              names[slot(i, j, k)] = -1;
              V3 total{0, 0, 0};
              int count = 0;
              for (int axis = 0; axis < 3; axis++) {
                for (int e = 0; e < 4; e++) {
                  int a[3] = {0, 0, 0};
                  a[(axis + 1) % 3] = e & 1;
                  a[(axis + 2) % 3] = e >> 1;
                  int b[3] = {a[0], a[1], a[2]};
                  b[axis] = 1;
                  float va = values[node(i + a[0], j + a[1], k + a[2])], vb = values[node(i + b[0], j + b[1], k + b[2])];
                  if ((va < 0.0f) == (vb < 0.0f)) continue;
                  total = total + mix(place(i + a[0], j + a[1], k + a[2]), place(i + b[0], j + b[1], k + b[2]), va / (va - vb));
                  count++;
                }
              }
              if (count == 0) continue;
              V3 middle = total * (1.0f / float(count));
              V3 p = middle;
              V3 slope{0, 1, 0};
              for (int step = 0; step < 3; step++) {
                slope = field_normal(field, p, 0.0012f);
                float steep = dot(slope, slope);
                if (step == 2 || steep < 1e-6f) break;
                V3 shift = slope * (field(p) / steep);
                float far = length(shift);
                p = p - (far > cell * 0.5f ? shift * (cell * 0.5f / far) : shift);
              }
              uint32_t tag = material;
              if (mask) tag |= uint32_t(clampf(128.0f + mask(p) * 2000.0f, 0.0f, 255.0f)) << 24;
              names[slot(i, j, k)] = int32_t(mesh.add({p, normalize(slope), {p.z, p.y}, tag}));
            }
          }
        }
        for (int axis = 0; axis < 3; axis++) {
          int u = (axis + 1) % 3, v = (axis + 2) % 3;
          for (int k = 1; k < kNodes - 1; k++) {
            for (int j = 1; j < kNodes - 1; j++) {
              for (int i = 1; i < kNodes - 1; i++) {
                int at[3] = {i, j, k};
                int next[3] = {i, j, k};
                next[axis]++;
                float va = values[node(i, j, k)], vb = values[node(next[0], next[1], next[2])];
                if ((va < 0.0f) == (vb < 0.0f)) continue;
                int32_t ring[4];
                for (int e = 0; e < 4; e++) {
                  int c[3] = {at[0], at[1], at[2]};
                  if (e == 0 || e == 3) c[u]--;
                  if (e == 0 || e == 1) c[v]--;
                  ring[e] = names[slot(c[0], c[1], c[2])];
                }
                if (ring[0] < 0 || ring[1] < 0 || ring[2] < 0 || ring[3] < 0) continue;
                uint32_t q[4] = {uint32_t(ring[0]), uint32_t(ring[1]), uint32_t(ring[2]), uint32_t(ring[3])};
                if (va >= 0.0f) {
                  uint32_t swap = q[1];
                  q[1] = q[3];
                  q[3] = swap;
                }
                V3 d0 = mesh.vertices[q[0]].pos - mesh.vertices[q[2]].pos;
                V3 d1 = mesh.vertices[q[1]].pos - mesh.vertices[q[3]].pos;
                if (dot(d0, d0) < dot(d1, d1)) {
                  mesh.triangle(q[0], q[1], q[2]);
                  mesh.triangle(q[0], q[2], q[3]);
                } else {
                  mesh.triangle(q[1], q[2], q[3]);
                  mesh.triangle(q[1], q[3], q[0]);
                }
              }
            }
          }
        }
      }
    }
  }
  std::free(values);
  std::free(names);
}
