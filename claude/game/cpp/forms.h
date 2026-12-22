#pragma once
#include "sdf.h"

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
  kBlur = 14,
  kCover = 15,
  kFoam = 16,
  kLouvre = 17,
  kButton = 18,
  kLens = 19,
  kSpoke = 20,
  kPlate = 21,
  kBoard = 22,
  kHousing = 23,
  kRing = 24,
  kNut = 25,
  kFace = 26,
  kGrip = 27,
  kGlove = 28,
  kLed = 29,
  kDial = 30,
  kSleeve = 31,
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
      uint32_t q[4] = {base + r * stride + c, base + r * stride + c + 1, base + (r + 1) * stride + c, base + (r + 1) * stride + c + 1};
      uint32_t first = mesh.vertices[q[0]].material;
      if (mesh.vertices[q[1]].material != first || mesh.vertices[q[2]].material != first || mesh.vertices[q[3]].material != first) {
        float u = (c + 0.5f) / columns, v = (r + 0.5f) / rows;
        uint32_t own = shade(position(u, v), u, v);
        for (uint32_t& name : q) {
          Vertex copy = mesh.vertices[name];
          copy.material = own;
          name = mesh.add(copy);
        }
      }
      mesh.triangle(q[0], q[2], q[1]);
      mesh.triangle(q[1], q[2], q[3]);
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

inline float spline(float a, float b, float c, float d, float ta, float tb, float tc, float td, float t) {
  float span = tc - tb;
  float x = (t - tb) / span;
  float m0 = (c - a) / (tc - ta) * span;
  float m1 = (d - b) / (td - tb) * span;
  float x2 = x * x, x3 = x2 * x;
  return (2 * x3 - 3 * x2 + 1) * b + (x3 - 2 * x2 + x) * m0 + (-2 * x3 + 3 * x2) * c + (x3 - x2) * m1;
}

inline Section section_at(const Section* s, int n, float z) {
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

inline float signed_power(float x, float p) {
  return x < 0 ? -std::pow(-x, p) : std::pow(x, p);
}

inline V3 on_section(const Section& s, float u) {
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

inline V3 path_point(const V3* points, int n, float t) {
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

inline void tube(Mesh& mesh, const V3* points, int n, float wide, float thin, V3 wide_axis, uint32_t material, int rows,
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

inline void strut(Mesh& mesh, V3 a, V3 b, float chord, float thickness, uint32_t material) {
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

inline void block(Mesh& mesh, V3 centre, V3 half, float round, uint32_t material) {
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
  constexpr int kLoop = 48;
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

struct Moving {
  Mesh& mesh;
  uint32_t first;
  float mark;

  Moving(Mesh& m, float name) : mesh(m), first(m.vertex_count), mark(name) {}
  ~Moving() {
    for (uint32_t i = first; i < mesh.vertex_count; i++) mesh.vertices[i].uv = {mark, 0};
  }
};

constexpr float kRearFlaps = 10.0f;
constexpr float kFrontFlaps = 11.0f;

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
  for (int side = 0; side < 4; side++) {
    auto rim = [&](float t, float v) {
      float a = side == 0 ? t : side == 1 ? 1.0f : side == 2 ? 1.0f - t : 0.0f;
      float b = side == 0 ? 0.0f : side == 1 ? t : side == 2 ? 1.0f : 1.0f - t;
      return mix(back(a, b), front(a, b), v);
    };
    grid(mesh, 1, side % 2 == 0 ? columns : rows, rim, shade);
  }
}

constexpr float kFrontAxle = -1.836f;
constexpr float kRearAxle = 1.564f;
constexpr float kFrontWheelX = 0.810f;
constexpr float kRearWheelX = 0.7625f;
constexpr float kHub = 0.355f;

inline float table(const V2* p, int n, float x) {
  if (x <= p[0].x) return p[0].y;
  if (x >= p[n - 1].x) return p[n - 1].y;
  int i = 0;
  while (i < n - 2 && x > p[i + 1].x) i++;
  const V2 &b = p[i], &c = p[i + 1], &a = p[i > 0 ? i - 1 : i], &d = p[i < n - 2 ? i + 2 : i + 1];
  return curve(a.y, b.y, c.y, d.y, a.x, b.x, c.x, d.x, x);
}

template <int N>
float table(const V2 (&p)[N], float x) {
  return table(p, N, x);
}

inline void pebble(Mesh& mesh, V3 centre, V3 half, float power, int detail, uint32_t material) {
  Part part(mesh, 70.0f);
  grid(
      mesh, detail, detail * 2,
      [&](float u, float v) {
        float a = u * kTau, b = (v - 0.5f) * kPi;
        float cb = signed_power(std::cos(b), 2.0f / power), sb = signed_power(std::sin(b), 2.0f / power);
        return centre + V3{signed_power(std::cos(a), 2.0f / power) * cb * half.x, sb * half.y,
                           signed_power(std::sin(a), 2.0f / power) * cb * half.z};
      },
      [&](V3, float, float) { return material; });
}

inline void arm(Mesh& mesh, V3 outer, V3 inner, float chord, float thickness, float flare, uint32_t material) {
  Part part(mesh, 60.0f);
  V3 along = normalize(inner - outer);
  V3 back = normalize(V3{0, 0, 1} - along * along.z);
  V3 up = cross(back, along);
  auto position = [&](float u, float v) {
    float root = smooth(0.84f, 1.0f, v) * flare + smooth(0.10f, 0.0f, v) * flare * 0.5f;
    float wide = chord * 0.5f * (1.0f + root), tall = thickness * 0.5f * (1.0f + root * 1.6f);
    float a = u * kTau, x = std::cos(a);
    float shape = std::sqrt(clampf((1.0f + x) * 0.5f, 0, 1)) * (1.2f - 0.45f * (1.0f + x) * 0.5f);
    return mix(outer, inner, v) - back * (x * wide) + up * (std::sin(a) * tall * mixf(1.0f, shape, 0.75f));
  };
  grid(mesh, 28, 28, position, [&](V3, float, float) { return material; });
}

inline void bolt(Mesh& mesh, V3 centre, V3 axis, float radius, float height, uint32_t material) {
  V3 points[2] = {centre - axis * height, centre + axis * height};
  V3 wide = std::fabs(axis.y) > 0.7f ? V3{1, 0, 0} : V3{0, 1, 0};
  tube(mesh, points, 2, radius, radius, wide, material, 1, 12);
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

inline V2 polyline(const V2* points, int n, float t) {
  float x = t * (n - 1);
  int i = int(x);
  if (i > n - 2) i = n - 2;
  float f = x - i;
  return {mixf(points[i].x, points[i + 1].x, f), mixf(points[i].y, points[i + 1].y, f)};
}
