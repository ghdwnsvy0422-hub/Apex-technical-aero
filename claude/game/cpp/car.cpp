#include "apex.h"

namespace {

enum Material : uint32_t {
  kPaint = 0,
  kCarbon = 1,
  kTyre = 2,
  kRim = 3,
  kHelmet = 4,
  kDark = 5,
  kSuit = 6,
  kVisor = 7,
  kRainLight = 8,
  kBrake = 9,
  kMetal = 10,
  kMirror = 11,
  kAccent = 12,
  kScreen = 13,
  kBlurDisc = 14,
  kSpoke = 15,
};

struct Part {
  Mesh& mesh;
  uint32_t first_vertex;
  uint32_t first_index;
  float crease;

  Part(Mesh& m, float crease_degrees)
      : mesh(m), first_vertex(m.vertex_count), first_index(m.index_count), crease(crease_degrees) {}

  ~Part() {
    float volume = 0.0f;
    V3 origin = mesh.vertices[first_vertex].pos;
    for (uint32_t i = first_index; i < mesh.index_count; i += 3) {
      V3 a = mesh.vertices[mesh.indices[i]].pos - origin;
      V3 b = mesh.vertices[mesh.indices[i + 1]].pos - origin;
      V3 c = mesh.vertices[mesh.indices[i + 2]].pos - origin;
      volume += dot(a, cross(b, c));
    }
    if (volume < 0.0f) {
      for (uint32_t i = first_index; i < mesh.index_count; i += 3) {
        uint32_t swap = mesh.indices[i + 1];
        mesh.indices[i + 1] = mesh.indices[i + 2];
        mesh.indices[i + 2] = swap;
      }
    }
    smooth_normals(mesh, first_vertex, first_index, crease);
  }
};

template <class Position, class Shade>
void grid(Mesh& mesh, int rows, int columns, Position position, Shade shade) {
  uint32_t base = mesh.vertex_count;
  for (int r = 0; r <= rows; r++) {
    for (int c = 0; c <= columns; c++) {
      float u = float(c) / columns, v = float(r) / rows;
      V3 p = position(u, v);
      mesh.add({p, {0, 1, 0}, {u, v}, shade(p, u, v)});
    }
  }
  uint32_t stride = columns + 1;
  for (int r = 0; r < rows; r++) {
    for (int c = 0; c < columns; c++) {
      uint32_t a = base + r * stride + c;
      mesh.triangle(a, a + stride, a + 1);
      mesh.triangle(a + 1, a + stride, a + stride + 1);
    }
  }
}

template <class Position>
void cap(Mesh& mesh, int columns, float v, V3 centre, uint32_t material, bool flip, Position position) {
  uint32_t middle = mesh.add({centre, {0, 1, 0}, {0.5f, v}, material});
  uint32_t base = mesh.vertex_count;
  for (int c = 0; c <= columns; c++) {
    float u = float(c) / columns;
    mesh.add({position(u, v), {0, 1, 0}, {u, v}, material});
  }
  for (int c = 0; c < columns; c++) {
    if (flip) {
      mesh.triangle(middle, base + c + 1, base + c);
    } else {
      mesh.triangle(middle, base + c, base + c + 1);
    }
  }
}

struct Section {
  float z, cx, cy, half_width, top, bottom, top_power, bottom_power, undercut;
};

float spline(float a, float b, float c, float d, float ta, float tb, float tc, float td, float t) {
  float span = tc - tb;
  float x = (t - tb) / span;
  float m0 = (c - a) / (tc - ta) * span;
  float m1 = (d - b) / (td - tb) * span;
  float x2 = x * x, x3 = x2 * x;
  return (2 * x3 - 3 * x2 + 1) * b + (x3 - 2 * x2 + x) * m0 + (-2 * x3 + 3 * x2) * c + (x3 - x2) * m1;
}

Section section_at(const Section* s, int n, float z) {
  int i = 0;
  while (i < n - 2 && z > s[i + 1].z) i++;
  const Section& b = s[i];
  const Section& c = s[i + 1];
  const Section& a = s[i > 0 ? i - 1 : i];
  const Section& d = s[i < n - 2 ? i + 2 : i + 1];
  auto pick = [&](float Section::*m) {
    float ta = i > 0 ? a.z : b.z - (c.z - b.z);
    float td = i < n - 2 ? d.z : c.z + (c.z - b.z);
    float va = i > 0 ? a.*m : 2 * b.*m - c.*m;
    float vd = i < n - 2 ? d.*m : 2 * c.*m - b.*m;
    return spline(va, b.*m, c.*m, vd, ta, b.z, c.z, td, z);
  };
  return {z,
          pick(&Section::cx),
          pick(&Section::cy),
          pick(&Section::half_width),
          pick(&Section::top),
          pick(&Section::bottom),
          pick(&Section::top_power),
          pick(&Section::bottom_power),
          pick(&Section::undercut)};
}

float signed_power(float x, float p) {
  return x < 0 ? -std::pow(-x, p) : std::pow(x, p);
}

V3 on_section(const Section& s, float u) {
  float angle = u * kTau;
  float c = std::cos(angle), y = std::sin(angle);
  float power = y >= 0 ? s.top_power : s.bottom_power;
  float height = y >= 0 ? s.top : s.bottom;
  float px = signed_power(c, 2.0f / power);
  float py = signed_power(y, 2.0f / power);
  float side = s.cx < 0 ? -1.0f : 1.0f;
  float tuck = py < 0 ? s.undercut * -py : 0.0f;
  return {s.cx + px * s.half_width - side * tuck, s.cy + py * height, s.z};
}

template <class Warp, class Shade>
void loft(Mesh& mesh, const Section* s, int n, int rows, int columns, float crease, Warp warp, Shade shade,
          uint32_t front_material, uint32_t back_material) {
  Part part(mesh, crease);
  float z0 = s[0].z, z1 = s[n - 1].z;
  auto position = [&](float u, float v) { return warp(on_section(section_at(s, n, mixf(z0, z1, v)), u)); };
  grid(mesh, rows, columns, position, shade);
  V3 front{s[0].cx, s[0].cy, z0}, back{s[n - 1].cx, s[n - 1].cy, z1};
  cap(mesh, columns, 0.0f, front, front_material, false, position);
  cap(mesh, columns, 1.0f, back, back_material, true, position);
}

V3 path_point(const V3* points, int n, float t) {
  float x = t * (n - 1);
  int i = int(x);
  if (i > n - 2) i = n - 2;
  float f = x - i;
  V3 b = points[i], c = points[i + 1];
  V3 a = i > 0 ? points[i - 1] : b * 2 - c;
  V3 d = i < n - 2 ? points[i + 2] : c * 2 - b;
  V3 m0 = (c - a) * 0.5f, m1 = (d - b) * 0.5f;
  float f2 = f * f, f3 = f2 * f;
  return b * (2 * f3 - 3 * f2 + 1) + m0 * (f3 - 2 * f2 + f) + c * (-2 * f3 + 3 * f2) + m1 * (f3 - f2);
}

void tube(Mesh& mesh, const V3* points, int n, float wide, float thin, V3 wide_axis, uint32_t material, int rows,
          int columns) {
  Part part(mesh, 50.0f);
  auto position = [&](float u, float v) {
    V3 p = path_point(points, n, v);
    V3 ahead = path_point(points, n, clampf(v + 0.01f, 0, 1));
    V3 behind = path_point(points, n, clampf(v - 0.01f, 0, 1));
    V3 along = normalize(ahead - behind);
    V3 side = normalize(wide_axis - along * dot(wide_axis, along));
    V3 up = cross(along, side);
    float angle = u * kTau;
    return p + side * (std::cos(angle) * wide) + up * (std::sin(angle) * thin);
  };
  auto shade = [&](V3, float, float) { return material; };
  grid(mesh, rows, columns, position, shade);
  cap(mesh, columns, 0.0f, points[0], material, false, position);
  cap(mesh, columns, 1.0f, points[n - 1], material, true, position);
}

void strut(Mesh& mesh, V3 a, V3 b, float chord, float thickness, uint32_t material) {
  V3 points[2] = {a, b};
  tube(mesh, points, 2, chord, thickness, {0, 0, 1}, material, 3, 14);
}

template <class Shade>
void ellipsoid(Mesh& mesh, V3 centre, V3 radius, int detail, Shade shade) {
  Part part(mesh, 80.0f);
  grid(
      mesh, detail, detail * 2,
      [&](float u, float v) {
        float a = u * kTau, b = (v - 0.5f) * kPi;
        return centre + V3{std::cos(a) * std::cos(b) * radius.x, std::sin(b) * radius.y,
                           std::sin(a) * std::cos(b) * radius.z};
      },
      shade);
}

void block(Mesh& mesh, V3 centre, V3 half, float round, uint32_t material) {
  float power = 2.0f + 0.5f / (round + 0.02f);
  Section s[2] = {{centre.z - half.z, centre.x, centre.y, half.x, half.y, half.y, power, power, 0},
                  {centre.z + half.z, centre.x, centre.y, half.x, half.y, half.y, power, power, 0}};
  loft(
      mesh, s, 2, 1, 32, 35.0f, [](V3 p) { return p; }, [&](V3, float, float) { return material; }, material,
      material);
}

template <class Frame>
void wing(Mesh& mesh, int spans, float thickness, float camber, uint32_t top, uint32_t bottom, Frame frame) {
  Part part(mesh, 48.0f);
  constexpr int kLoop = 36;
  auto foil = [&](float u) {
    float angle = u * kTau;
    float x = 0.5f + 0.5f * std::cos(angle);
    float half = 5.0f * thickness *
                 (0.2969f * std::sqrt(x) - 0.126f * x - 0.3516f * x * x + 0.2843f * x * x * x - 0.1036f * x * x * x * x);
    float bend = -camber * 4.0f * x * (1.0f - x);
    float sign = std::sin(angle) >= 0 ? 1.0f : -1.0f;
    return V2{x, bend + sign * (half + 0.004f)};
  };
  auto position = [&](float u, float v) {
    V3 lead;
    float chord, pitch;
    frame(v, lead, chord, pitch);
    V2 f = foil(u);
    float c = std::cos(pitch), s = std::sin(pitch);
    float along = f.x * chord, up = f.y * chord;
    return lead + V3{0, along * s + up * c, along * c - up * s};
  };
  grid(mesh, spans, kLoop, position, [&](V3, float u, float) { return u < 0.5f ? top : bottom; });
  V3 lead;
  float chord, pitch;
  frame(0.0f, lead, chord, pitch);
  cap(mesh, kLoop, 0.0f, lead + V3{0, 0.5f * chord * std::sin(pitch), 0.5f * chord * std::cos(pitch)}, bottom, false,
      position);
  frame(1.0f, lead, chord, pitch);
  cap(mesh, kLoop, 1.0f, lead + V3{0, 0.5f * chord * std::sin(pitch), 0.5f * chord * std::cos(pitch)}, bottom, true,
      position);
}

template <class Outline>
void panel(Mesh& mesh, int rows, int columns, float thickness, uint32_t material, Outline outline) {
  Part part(mesh, 40.0f);
  auto shade = [&](V3, float, float) { return material; };
  auto normal_at = [&](float u, float v) {
    float e = 0.01f;
    V3 du = outline(clampf(u + e, 0, 1), v) - outline(clampf(u - e, 0, 1), v);
    V3 dv = outline(u, clampf(v + e, 0, 1)) - outline(u, clampf(v - e, 0, 1));
    return normalize(cross(du, dv));
  };
  auto face = [&](float sign) {
    return [&, sign](float u, float v) { return outline(u, v) + normal_at(u, v) * (sign * thickness * 0.5f); };
  };
  auto front = face(1.0f), back = face(-1.0f);
  grid(mesh, rows, columns, front, shade);
  grid(mesh, rows, columns, [&](float u, float v) { return back(1.0f - u, v); }, shade);
  auto rim = [&](float u, float v) {
    float x = u * 4.0f;
    int side = int(x) % 4;
    float t = x - int(x);
    if (u >= 1.0f) {
      side = 3;
      t = 1.0f;
    }
    float a = side == 0 ? t : side == 1 ? 1.0f : side == 2 ? 1.0f - t : 0.0f;
    float b = side == 0 ? 0.0f : side == 1 ? t : side == 2 ? 1.0f : 1.0f - t;
    return mix(back(a, b), front(a, b), v);
  };
  grid(mesh, 1, 4 * (rows > columns ? rows : columns), rim, shade);
}

float cockpit_mask(float x, float z) {
  float a = x / 0.235f, b = (z + 0.36f) / 0.47f;
  return a * a * a * a + b * b * b * b;
}

void build_tub(Mesh& mesh) {
  const Section s[] = {
      {-3.05f, 0, 0.200f, 0.060f, 0.016f, 0.016f, 2.4f, 2.4f, 0}, {-3.02f, 0, 0.203f, 0.098f, 0.032f, 0.030f, 2.4f, 2.4f, 0},
      {-2.93f, 0, 0.216f, 0.130f, 0.050f, 0.046f, 2.6f, 2.6f, 0}, {-2.60f, 0, 0.272f, 0.143f, 0.072f, 0.072f, 2.8f, 2.8f, 0},
      {-2.25f, 0, 0.345f, 0.162f, 0.105f, 0.105f, 3.0f, 3.0f, 0}, {-1.95f, 0, 0.395f, 0.186f, 0.135f, 0.140f, 3.2f, 3.0f, 0},
      {-1.50f, 0, 0.425f, 0.232f, 0.175f, 0.190f, 3.4f, 2.8f, 0}, {-1.10f, 0, 0.420f, 0.290f, 0.212f, 0.230f, 3.4f, 2.8f, 0},
      {-0.80f, 0, 0.405f, 0.332f, 0.243f, 0.260f, 3.3f, 2.8f, 0}, {-0.30f, 0, 0.390f, 0.362f, 0.268f, 0.290f, 3.2f, 3.0f, 0},
      {0.20f, 0, 0.380f, 0.365f, 0.270f, 0.290f, 3.0f, 3.0f, 0},  {0.70f, 0, 0.360f, 0.340f, 0.230f, 0.270f, 2.8f, 3.0f, 0},
      {1.30f, 0, 0.300f, 0.260f, 0.160f, 0.200f, 2.5f, 2.8f, 0},  {1.90f, 0, 0.270f, 0.150f, 0.110f, 0.130f, 2.3f, 2.4f, 0},
      {2.28f, 0, 0.290f, 0.070f, 0.070f, 0.060f, 2.2f, 2.2f, 0},
  };
  loft(
      mesh, s, 15, 260, 128, 60.0f,
      [](V3 p) {
        float mask = cockpit_mask(p.x, p.z);
        if (p.y > 0.42f && mask < 1.0f) p.y -= 0.40f * (1.0f - smooth(0.80f, 1.0f, mask));
        return p;
      },
      [](V3 p, float u, float) {
        bool inside = cockpit_mask(p.x, p.z) < 0.98f && u > 0.0f && u < 0.5f && p.z > -0.84f && p.z < 0.12f;
        return uint32_t(inside ? kDark : kPaint);
      },
      kPaint, kCarbon);

  constexpr int kRing = 33;
  V3 ring[kRing];
  for (int i = 0; i < kRing; i++) {
    float a = kTau * i / (kRing - 1);
    float x = signed_power(std::cos(a), 0.5f) * 0.238f;
    float z = signed_power(std::sin(a), 0.5f) * 0.474f - 0.36f;
    Section at = section_at(s, 15, z);
    float reach = clampf(std::fabs(x) / at.half_width, 0, 1);
    float y = at.cy + at.top * std::pow(1.0f - std::pow(reach, at.top_power), 1.0f / at.top_power);
    ring[i] = {x, y + 0.004f, z};
  }
  tube(mesh, ring, kRing, 0.020f, 0.016f, {0, 1, 0}, kCarbon, 160, 12);
}

void build_engine_cover(Mesh& mesh) {
  const Section s[] = {
      {0.085f, 0, 0.800f, 0.118f, 0.112f, 0.092f, 2.3f, 2.2f, 0}, {0.13f, 0, 0.795f, 0.134f, 0.128f, 0.110f, 2.3f, 2.2f, 0},
      {0.30f, 0, 0.745f, 0.158f, 0.178f, 0.250f, 2.2f, 2.2f, 0},  {0.60f, 0, 0.665f, 0.205f, 0.222f, 0.330f, 2.0f, 2.2f, 0},
      {1.00f, 0, 0.560f, 0.232f, 0.238f, 0.320f, 1.9f, 2.2f, 0},  {1.45f, 0, 0.470f, 0.205f, 0.205f, 0.260f, 1.8f, 2.2f, 0},
      {1.90f, 0, 0.405f, 0.130f, 0.145f, 0.180f, 1.8f, 2.2f, 0},  {2.22f, 0, 0.370f, 0.062f, 0.085f, 0.090f, 2.0f, 2.2f, 0},
  };
  loft(
      mesh, s, 8, 150, 96, 60.0f, [](V3 p) { return p; }, [](V3, float, float) { return uint32_t(kPaint); }, kDark,
      kCarbon);
  const Section inlet[] = {{0.080f, 0, 0.802f, 0.100f, 0.094f, 0.074f, 2.3f, 2.2f, 0},
                           {0.086f, 0, 0.802f, 0.100f, 0.094f, 0.074f, 2.3f, 2.2f, 0}};
  loft(
      mesh, inlet, 2, 1, 48, 30.0f, [](V3 p) { return p; }, [](V3, float, float) { return uint32_t(kDark); }, kDark,
      kDark);
  V3 lip[25];
  for (int i = 0; i < 25; i++) lip[i] = on_section(s[0], i / 24.0f);
  tube(mesh, lip, 25, 0.012f, 0.012f, {0, 0, 1}, kCarbon, 72, 10);

  panel(mesh, 10, 48, 0.012f, kPaint, [&](float u, float v) {
    float z = mixf(0.62f, 2.12f, u);
    Section at = section_at(s, 8, z);
    float low = at.cy + at.top - 0.03f;
    float high = mixf(0.885f, 0.835f, u) - 0.35f * std::pow(clampf((u - 0.86f) / 0.14f, 0, 1), 2.0f);
    float rise = smooth(0.0f, 0.18f, u);
    return V3{0.0f, mixf(low, high > low ? high : low, v * rise), z + 0.05f * v};
  });
  block(mesh, {0, 0.955f, 0.22f}, {0.028f, 0.020f, 0.055f}, 0.10f, kAccent);
  strut(mesh, {0, 0.90f, 0.22f}, {0, 0.945f, 0.22f}, 0.03f, 0.008f, kCarbon);
  V3 exhaust[2] = {{0, 0.455f, 1.95f}, {0, 0.475f, 2.34f}};
  tube(mesh, exhaust, 2, 0.052f, 0.052f, {1, 0, 0}, kMetal, 4, 28);
  V3 bore[2] = {{0, 0.475f, 2.330f}, {0, 0.4752f, 2.343f}};
  tube(mesh, bore, 2, 0.044f, 0.044f, {1, 0, 0}, kDark, 1, 28);
}

void build_sidepod(Mesh& mesh, float side) {
  Section s[] = {
      {-0.36f, 0.500f, 0.470f, 0.175f, 0.086f, 0.074f, 3.4f, 3.2f, 0.00f}, {-0.30f, 0.505f, 0.466f, 0.196f, 0.102f, 0.094f, 3.2f, 3.0f, 0.03f},
      {-0.10f, 0.512f, 0.450f, 0.218f, 0.128f, 0.160f, 2.9f, 2.6f, 0.12f}, {0.20f, 0.505f, 0.415f, 0.232f, 0.150f, 0.235f, 2.6f, 2.3f, 0.17f},
      {0.60f, 0.465f, 0.350f, 0.248f, 0.160f, 0.250f, 2.4f, 2.1f, 0.14f},  {1.00f, 0.385f, 0.270f, 0.255f, 0.140f, 0.190f, 2.2f, 2.1f, 0.08f},
      {1.40f, 0.275f, 0.200f, 0.222f, 0.105f, 0.130f, 2.0f, 2.1f, 0.02f},  {1.80f, 0.170f, 0.150f, 0.130f, 0.060f, 0.070f, 2.0f, 2.0f, 0.00f},
  };
  for (Section& section : s) section.cx *= side;
  loft(
      mesh, s, 8, 130, 80, 55.0f, [](V3 p) { return p; }, [](V3, float, float) { return uint32_t(kPaint); }, kDark,
      kCarbon);
  V3 lip[33];
  for (int i = 0; i < 33; i++) lip[i] = on_section(s[0], i / 32.0f);
  tube(mesh, lip, 33, 0.013f, 0.011f, {0, 0, 1}, kCarbon, 96, 10);
  for (int i = 0; i < 9; i++) {
    float z = 0.42f + 0.052f * i;
    Section at = section_at(s, 8, z);
    float x0 = at.cx - side * at.half_width * 0.18f, x1 = at.cx + side * at.half_width * 0.42f;
    float r0 = 0.18f, r1 = 0.42f;
    auto lid = [&](float r) { return at.cy + at.top * std::pow(1.0f - std::pow(r, at.top_power), 1.0f / at.top_power); };
    strut(mesh, {x0, lid(r0) - 0.002f, z}, {x1, lid(r1) - 0.002f, z + 0.03f}, 0.014f, 0.007f, kDark);
  }
}

float floor_half_width(float z) {
  float w = mixf(0.34f, 0.70f, smooth(-1.02f, -0.62f, z));
  w = mixf(w, 0.755f, smooth(-0.6f, 0.3f, z));
  w = mixf(w, 0.545f, smooth(1.02f, 1.26f, z));
  return mixf(w, 0.50f, smooth(1.4f, 2.2f, z));
}

void build_floor(Mesh& mesh) {
  panel(mesh, 90, 48, 0.018f, kCarbon, [](float u, float v) {
    float z = mixf(-1.02f, 1.62f, v);
    float across = (u - 0.5f) * 2.0f;
    float w = floor_half_width(z);
    float edge = smooth(0.90f, 1.0f, std::fabs(across));
    float mouth = 0.12f * (1.0f - smooth(-1.02f, -0.55f, z));
    return V3{across * w, 0.058f + mouth + 0.026f * edge * smooth(-0.5f, 0.0f, z), z};
  });
  panel(mesh, 24, 24, 0.016f, kCarbon, [](float u, float v) {
    float z = mixf(1.60f, 2.28f, v);
    float across = (u - 0.5f) * 2.0f;
    return V3{across * 0.52f, 0.058f + 0.235f * std::pow(v, 1.5f), z};
  });
  for (float x : {-0.52f, -0.34f, -0.17f, 0.17f, 0.34f, 0.52f}) {
    panel(mesh, 6, 18, 0.008f, kCarbon, [&](float u, float v) {
      float z = mixf(1.62f, 2.30f, u);
      float roof = 0.058f + 0.235f * std::pow(u, 1.5f);
      return V3{x, mixf(0.05f + 0.04f * u, roof, v), z};
    });
  }
  for (float side : {-1.0f, 1.0f}) {
    for (int i = 0; i < 4; i++) {
      float x = 0.24f + 0.10f * i;
      panel(mesh, 8, 20, 0.007f, kCarbon, [&](float u, float v) {
        float z = mixf(-1.08f + 0.05f * i, -0.42f, u);
        float flare = 0.09f * (1.0f - u) * (1.0f - u);
        return V3{side * (x + flare + 0.05f * u), mixf(0.05f, 0.215f - 0.09f * u, v), z};
      });
    }
    panel(mesh, 4, 30, 0.007f, kCarbon, [&](float u, float v) {
      float z = mixf(0.15f, 1.0f, u);
      return V3{side * (floor_half_width(z) - 0.03f), mixf(0.07f, 0.125f - 0.03f * std::cos(u * kPi * 5.0f), v), z};
    });
  }
  block(mesh, {0, 0.036f, 0.1f}, {0.15f, 0.010f, 1.5f}, 0.0f, kDark);
}

void build_front_wing(Mesh& mesh) {
  for (int element = 0; element < 4; element++) {
    for (float side : {-1.0f, 1.0f}) {
      uint32_t top = element == 3 ? kAccent : (element == 0 ? kCarbon : kPaint);
      wing(mesh, 40, element == 0 ? 0.11f : 0.09f, 0.055f, top, kCarbon, [&](float v, V3& lead, float& chord, float& pitch) {
        float start = element == 0 ? 0.0f : 0.125f;
        float x = mixf(start, 0.935f, v);
        float t = x / 0.935f;
        float hump = std::sin(clampf(t, 0, 1) * kPi);
        float outer = smooth(0.72f, 1.0f, t);
        lead.x = side * x;
        lead.z = -3.13f + element * 0.128f + 0.17f * t * t - 0.05f * outer * element / 3.0f;
        lead.y = 0.078f + 0.028f * hump * (1.0f - element * 0.12f) + element * (0.050f - 0.012f * outer) +
                 (element > 0 ? 0.03f * (1.0f - smooth(0.12f, 0.45f, t)) : 0.075f * (1.0f - smooth(0.02f, 0.28f, t)));
        chord = (element == 0 ? 0.185f : 0.158f - 0.008f * element) * (1.0f - 0.16f * outer);
        pitch = (element == 0 ? 0.06f : 0.16f + 0.13f * element) * (1.0f - 0.35f * outer);
      });
    }
  }
  for (float side : {-1.0f, 1.0f}) {
    panel(mesh, 18, 30, 0.010f, kPaint, [&](float u, float v) {
      float z = mixf(-3.00f + 0.10f * v * v, -2.50f, u);
      float top = 0.185f + 0.135f * smooth(0.0f, 0.75f, u);
      float y = mixf(0.050f, top, v);
      float bow = 0.030f * std::sin(v * kPi) + 0.035f * u * u;
      return V3{side * (0.935f + bow - 0.02f), y, z};
    });
    panel(mesh, 6, 26, 0.009f, kCarbon, [&](float u, float v) {
      float z = mixf(-2.98f, -2.52f, u);
      return V3{side * (0.92f + 0.055f * v), 0.050f + 0.018f * v * v, z};
    });
    strut(mesh, {side * 0.105f, 0.17f, -2.98f}, {side * 0.105f, 0.115f, -3.02f}, 0.10f, 0.010f, kCarbon);
    for (float x : {0.36f, 0.66f}) {
      panel(mesh, 5, 14, 0.005f, kCarbon, [&](float u, float v) {
        return V3{side * x, mixf(0.105f, 0.155f + 0.12f * u, v), mixf(-2.98f, -2.62f, u) + 0.08f * x};
      });
    }
  }
}

void build_rear_wing(Mesh& mesh) {
  auto bend = [](float t) { return smooth(0.80f, 1.0f, std::fabs(t)); };
  wing(mesh, 64, 0.10f, 0.095f, kCarbon, kCarbon, [&](float v, V3& lead, float& chord, float& pitch) {
    float t = v * 2 - 1;
    lead = {t * 0.475f, 0.775f + 0.022f * std::cos(t * kPi) - 0.02f * bend(t), 1.98f + 0.02f * bend(t)};
    chord = 0.300f - 0.02f * bend(t);
    pitch = 0.17f;
  });
  wing(mesh, 64, 0.085f, 0.075f, kAccent, kPaint, [&](float v, V3& lead, float& chord, float& pitch) {
    float t = v * 2 - 1;
    lead = {t * 0.475f, 0.850f - 0.008f * bend(t), 2.245f};
    chord = 0.170f - 0.02f * bend(t);
    pitch = 0.58f;
  });
  for (int element = 0; element < 2; element++) {
    wing(mesh, 40, 0.09f, 0.07f, kCarbon, kCarbon, [&](float v, V3& lead, float& chord, float& pitch) {
      float t = v * 2 - 1;
      lead = {t * 0.40f, 0.345f + 0.055f * element + 0.03f * t * t, 2.06f + 0.11f * element};
      chord = 0.17f;
      pitch = 0.22f + 0.2f * element;
    });
  }
  for (float side : {-1.0f, 1.0f}) {
    panel(mesh, 40, 34, 0.012f, kPaint, [&](float u, float v) {
      float front = mixf(2.02f, 1.93f, smooth(0.25f, 0.8f, v));
      float back = mixf(2.24f, 2.46f, smooth(0.30f, 0.62f, v));
      float pinch = smooth(0.0f, 0.42f, v);
      float corner = 0.06f * std::pow(clampf((v - 0.86f) / 0.14f, 0, 1), 2.0f);
      float z = mixf(front + corner, back - corner, u);
      return V3{side * mixf(0.395f, 0.482f, pinch), mixf(0.24f, 0.945f, v), z};
    });
    V3 pylon[4] = {{side * 0.075f, 0.44f, 2.05f},
                   {side * 0.075f, 0.68f, 1.97f},
                   {side * 0.075f, 0.845f, 1.99f},
                   {side * 0.075f, 0.815f, 2.09f}};
    tube(mesh, pylon, 4, 0.045f, 0.007f, {0, 0, 1}, kCarbon, 30, 14);
  }
  block(mesh, {0, 0.350f, 2.44f}, {0.034f, 0.060f, 0.040f}, 0.02f, kDark);
  block(mesh, {0, 0.350f, 2.482f}, {0.027f, 0.052f, 0.004f}, 0.02f, kRainLight);
}

void build_suspension(Mesh& mesh) {
  for (float side : {-1.0f, 1.0f}) {
    auto front = [&](float x, float y, float z) { return V3{side * x, y, z}; };
    float hub = 0.665f;
    strut(mesh, front(0.17f, 0.500f, -2.18f), front(hub, 0.490f, -1.98f), 0.040f, 0.010f, kCarbon);
    strut(mesh, front(0.20f, 0.515f, -1.62f), front(hub, 0.490f, -1.90f), 0.040f, 0.010f, kCarbon);
    strut(mesh, front(0.14f, 0.290f, -2.20f), front(hub, 0.215f, -1.98f), 0.040f, 0.010f, kCarbon);
    strut(mesh, front(0.18f, 0.270f, -1.60f), front(hub, 0.215f, -1.90f), 0.040f, 0.010f, kCarbon);
    strut(mesh, front(0.17f, 0.520f, -1.92f), front(0.60f, 0.250f, -1.94f), 0.022f, 0.012f, kCarbon);
    strut(mesh, front(0.16f, 0.420f, -2.24f), front(hub, 0.400f, -2.10f), 0.026f, 0.009f, kCarbon);
    strut(mesh, front(0.12f, 0.440f, 1.34f), front(0.62f, 0.480f, 1.62f), 0.042f, 0.010f, kCarbon);
    strut(mesh, front(0.09f, 0.430f, 1.96f), front(0.62f, 0.480f, 1.70f), 0.042f, 0.010f, kCarbon);
    strut(mesh, front(0.14f, 0.230f, 1.30f), front(0.62f, 0.220f, 1.62f), 0.042f, 0.010f, kCarbon);
    strut(mesh, front(0.10f, 0.240f, 1.98f), front(0.62f, 0.220f, 1.70f), 0.042f, 0.010f, kCarbon);
    strut(mesh, front(0.12f, 0.330f, 1.66f), front(0.63f, 0.355f, 1.66f), 0.050f, 0.022f, kCarbon);
    strut(mesh, front(0.12f, 0.470f, 1.58f), front(0.58f, 0.260f, 1.64f), 0.022f, 0.012f, kCarbon);
    for (int axle = 0; axle < 2; axle++) {
      float z = axle == 0 ? -1.944f : 1.656f;
      float x = axle == 0 ? 0.672f : 0.622f;
      V3 drum[2] = {front(x, 0.36f, z), front(x + 0.07f, 0.36f, z)};
      tube(mesh, drum, 2, 0.205f, 0.205f, {0, 0, 1}, kCarbon, 1, 40);
      panel(mesh, 8, 10, 0.008f, kCarbon, [&](float u, float v) {
        float a = mixf(0.20f, 1.05f, v) * kPi;
        float r = 0.215f;
        return V3{side * (x - 0.055f + 0.07f * u), 0.36f + r * std::sin(a), z - r * std::cos(a)};
      });
    }
    panel(mesh, 26, 6, 0.007f, kCarbon, [&](float u, float v) {
      float a = mixf(0.18f, 0.66f, v) * kPi;
      return V3{side * mixf(0.655f, 0.735f, u), 0.36f + 0.392f * std::sin(a), -1.944f - 0.392f * std::cos(a)};
    });
  }
}

void build_cockpit(Mesh& mesh) {
  for (float side : {-1.0f, 1.0f}) {
    V3 hoop[7] = {{0, 0.868f, -0.700f},           {side * 0.115f, 0.872f, -0.640f}, {side * 0.225f, 0.872f, -0.480f},
                  {side * 0.282f, 0.862f, -0.270f}, {side * 0.300f, 0.835f, -0.060f}, {side * 0.292f, 0.770f, 0.100f},
                  {side * 0.272f, 0.660f, 0.190f}};
    tube(mesh, hoop, 7, 0.030f, 0.021f, {0, 1, 0}, kPaint, 72, 18);
    block(mesh, {side * 0.475f, 0.700f, -0.640f}, {0.092f, 0.036f, 0.030f}, 0.05f, kPaint);
    block(mesh, {side * 0.475f, 0.700f, -0.608f}, {0.080f, 0.026f, 0.003f}, 0.04f, kMirror);
    strut(mesh, {side * 0.29f, 0.615f, -0.60f}, {side * 0.42f, 0.672f, -0.64f}, 0.028f, 0.006f, kCarbon);
    strut(mesh, {side * 0.50f, 0.560f, -0.33f}, {side * 0.49f, 0.668f, -0.62f}, 0.022f, 0.005f, kCarbon);
    ellipsoid(mesh, {side * 0.185f, 0.500f, -0.12f}, {0.10f, 0.105f, 0.13f}, 18,
              [](V3, float, float) { return uint32_t(kSuit); });
    V3 arm[4] = {{side * 0.19f, 0.50f, -0.16f}, {side * 0.205f, 0.455f, -0.30f}, {side * 0.180f, 0.500f, -0.42f}, {side * 0.150f, 0.555f, -0.505f}};
    tube(mesh, arm, 4, 0.046f, 0.044f, {0, 1, 0}, kSuit, 24, 16);
    ellipsoid(mesh, {side * 0.138f, 0.575f, -0.525f}, {0.034f, 0.048f, 0.042f}, 14,
              [](V3, float, float) { return uint32_t(kDark); });
    ellipsoid(mesh, {side * 0.175f, 0.640f, 0.01f}, {0.045f, 0.060f, 0.15f}, 16,
              [](V3, float, float) { return uint32_t(kDark); });
  }
  V3 pillar[4] = {{0, 0.600f, -0.930f}, {0, 0.700f, -0.860f}, {0, 0.800f, -0.780f}, {0, 0.868f, -0.700f}};
  tube(mesh, pillar, 4, 0.034f, 0.012f, {0, 0, 1}, kPaint, 24, 18);
  ellipsoid(mesh, {0, 0.480f, -0.10f}, {0.19f, 0.13f, 0.15f}, 20, [](V3, float, float) { return uint32_t(kSuit); });
  ellipsoid(mesh, {0, 0.640f, 0.085f}, {0.17f, 0.085f, 0.055f}, 18, [](V3, float, float) { return uint32_t(kDark); });
  ellipsoid(mesh, {0, 0.725f, -0.115f}, {0.122f, 0.138f, 0.150f}, 56, [](V3 p, float, float) {
    float y = p.y - 0.725f, z = p.z + 0.115f;
    bool visor = z < -0.035f && y > -0.028f && y < 0.052f;
    return uint32_t(visor ? kVisor : kHelmet);
  });
  block(mesh, {0, 0.690f, -0.262f}, {0.052f, 0.020f, 0.012f}, 0.05f, kHelmet);
  {
    Section wheel[2] = {{-0.575f, 0, 0.585f, 0.135f, 0.070f, 0.072f, 4.0f, 3.2f, 0},
                        {-0.545f, 0, 0.590f, 0.128f, 0.064f, 0.066f, 4.0f, 3.2f, 0}};
    loft(
        mesh, wheel, 2, 2, 48, 40.0f, [](V3 p) { return V3{p.x, p.y, p.z - (p.y - 0.585f) * 0.35f}; },
        [](V3, float, float) { return uint32_t(kCarbon); }, kCarbon, kCarbon);
    panel(mesh, 1, 1, 0.003f, kScreen, [](float u, float v) {
      float y = mixf(0.590f, 0.640f, v);
      return V3{(u - 0.5f) * 0.115f, y, -0.541f - (y - 0.585f) * 0.35f};
    });
    for (int i = 0; i < 8; i++) {
      float x = (i % 4 - 1.5f) * 0.052f, y = i < 4 ? 0.572f : 0.545f;
      ellipsoid(mesh, {x, y, -0.541f - (y - 0.585f) * 0.35f}, {0.009f, 0.009f, 0.007f}, 8,
                [&](V3, float, float) { return uint32_t(i % 3 == 0 ? kAccent : kMetal); });
    }
  }
  strut(mesh, {0, 0.655f, -1.02f}, {0, 0.735f, -1.03f}, 0.006f, 0.004f, kMetal);
  V3 pitot[2] = {{0, 0.733f, -1.03f}, {0, 0.733f, -1.12f}};
  tube(mesh, pitot, 2, 0.004f, 0.004f, {1, 0, 0}, kMetal, 1, 10);
}

template <class Profile>
void lathe(Mesh& mesh, int rows, int columns, float crease, uint32_t material, Profile profile) {
  Part part(mesh, crease);
  grid(
      mesh, rows, columns,
      [&](float u, float v) {
        V2 p = profile(v);
        float a = u * kTau;
        return V3{p.x, p.y * std::sin(a), p.y * std::cos(a)};
      },
      [&](V3, float, float) { return material; });
}

V2 polyline(const V2* points, int n, float t) {
  float x = t * (n - 1);
  int i = int(x);
  if (i > n - 2) i = n - 2;
  float f = x - i;
  return {mixf(points[i].x, points[i + 1].x, f), mixf(points[i].y, points[i + 1].y, f)};
}

void build_wheel(Mesh& mesh, float width, float side) {
  float h = width * 0.5f;
  constexpr int kProfile = 65;
  V2 tyre[kProfile];
  for (int i = 0; i < kProfile; i++) {
    float t = float(i) / (kProfile - 1) * 2 - 1;
    float a = std::fabs(t), sign = t < 0 ? -1.0f : 1.0f;
    float axial, radius;
    if (a < 0.45f) {
      axial = a / 0.45f * (h - 0.050f);
      radius = 0.360f - 0.004f * (a / 0.45f) * (a / 0.45f);
    } else {
      float b = (a - 0.45f) / 0.55f;
      float angle = b * kPi * 0.5f;
      axial = h - 0.050f + 0.050f * std::pow(std::sin(clampf(angle * 1.75f, 0, kPi * 0.5f)), 0.9f) -
              0.022f * smooth(0.6f, 1.0f, b);
      radius = mixf(0.356f, 0.226f, std::pow(b, 1.7f));
    }
    tyre[i] = {sign * axial, radius};
  }
  lathe(mesh, 64, 96, 60.0f, kTyre, [&](float v) { return polyline(tyre, kProfile, v); });

  float face = side * (h - 0.030f);
  const V2 rim[] = {{side * (h - 0.018f), 0.2300f}, {side * (h - 0.014f), 0.2250f}, {side * (h - 0.020f), 0.2170f},
                    {side * (h - 0.050f), 0.2120f}, {side * (h - 0.110f), 0.2080f}, {-side * (h - 0.05f), 0.2080f},
                    {-side * (h - 0.018f), 0.2280f}};
  Part* open = new Part(mesh, 35.0f);
  grid(
      mesh, 24, 96,
      [&](float u, float v) {
        V2 p = polyline(rim, 7, v);
        float a = u * kTau;
        return V3{p.x, p.y * std::sin(a), p.y * std::cos(a)};
      },
      [](V3, float, float) { return uint32_t(kRim); });
  delete open;

  constexpr int kSpokes = 10;
  for (int i = 0; i < kSpokes; i++) {
    for (float split : {-1.0f, 1.0f}) {
      float a0 = kTau * i / kSpokes, a1 = a0 + split * 0.13f;
      V3 spoke[4];
      for (int k = 0; k < 4; k++) {
        float t = k / 3.0f;
        float r = mixf(0.050f, 0.216f, t);
        float a = mixf(a0, a1, smooth(0.15f, 1.0f, t));
        float x = face - side * (0.040f * (1.0f - t) * (1.0f - t) - 0.006f);
        spoke[k] = {x, r * std::sin(a), r * std::cos(a)};
      }
      tube(mesh, spoke, 4, 0.016f, 0.0065f, {1, 0, 0}, kSpoke, 12, 12);
    }
  }
  {
    Part disc_part(mesh, 80.0f);
    grid(
        mesh, 4, 64,
        [&](float u, float v) {
          float r = mixf(0.050f, 0.214f, v), a = u * kTau;
          return V3{face - side * 0.030f * (1.0f - v) * (1.0f - v), r * std::sin(a), r * std::cos(a)};
        },
        [](V3, float, float) { return uint32_t(kBlurDisc); });
  }
  V3 hub[2] = {{face - side * 0.075f, 0, 0}, {face - side * 0.018f, 0, 0}};
  tube(mesh, hub, 2, 0.058f, 0.058f, {0, 0, 1}, kRim, 1, 32);
  V3 nut[2] = {{face - side * 0.020f, 0, 0}, {face + side * 0.008f, 0, 0}};
  tube(mesh, nut, 2, 0.034f, 0.034f, {0, 0, 1}, kAccent, 1, 6);
  V3 disc[2] = {{face - side * 0.105f, 0, 0}, {face - side * 0.077f, 0, 0}};
  tube(mesh, disc, 2, 0.165f, 0.165f, {0, 0, 1}, kBrake, 1, 64);
  V3 drum[2] = {{face - side * 0.135f, 0, 0}, {face - side * 0.112f, 0, 0}};
  tube(mesh, drum, 2, 0.206f, 0.206f, {0, 0, 1}, kDark, 1, 48);
}

}

extern "C" Mesh* apex_build_car(uint32_t part) {
  Mesh* mesh = static_cast<Mesh*>(std::calloc(1, sizeof(Mesh)));
  if (part == 0) {
    build_tub(*mesh);
    build_engine_cover(*mesh);
    build_sidepod(*mesh, -1.0f);
    build_sidepod(*mesh, 1.0f);
    build_floor(*mesh);
    build_front_wing(*mesh);
    build_rear_wing(*mesh);
    build_suspension(*mesh);
    build_cockpit(*mesh);
  } else {
    build_wheel(*mesh, part <= 2 ? 0.305f : 0.405f, part % 2 == 1 ? -1.0f : 1.0f);
  }
  return mesh;
}

extern "C" void apex_free_mesh(Mesh* mesh) {
  if (!mesh) return;
  std::free(mesh->vertices);
  std::free(mesh->indices);
  std::free(mesh);
}
