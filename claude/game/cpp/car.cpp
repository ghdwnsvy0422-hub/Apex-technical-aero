#include "sdf.h"
#include "shape.h"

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

float table(const V2* p, int n, float x) {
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

void pebble(Mesh& mesh, V3 centre, V3 half, float power, int detail, uint32_t material) {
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

void arm(Mesh& mesh, V3 outer, V3 inner, float chord, float thickness, float flare, uint32_t material) {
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

void bolt(Mesh& mesh, V3 centre, V3 axis, float radius, float height, uint32_t material) {
  V3 points[2] = {centre - axis * height, centre + axis * height};
  V3 wide = std::fabs(axis.y) > 0.7f ? V3{1, 0, 0} : V3{0, 1, 0};
  tube(mesh, points, 2, radius, radius, wide, material, 1, 12);
}

float floor_half_width(float z) {
  float w = mixf(0.330f, 0.700f, smooth(-1.10f, -0.62f, z));
  w = mixf(w, 0.725f, smooth(-0.5f, 0.4f, z));
  return mixf(w, 0.555f, smooth(1.02f, 1.20f, z));
}

void build_board(Mesh& mesh, float side) {
  static const V2 roof[] = {{-1.105f, 0.434f}, {-0.850f, 0.438f}, {-0.830f, 0.432f}, {-0.552f, 0.276f}};
  static const V2 base[] = {{-1.105f, 0.084f}, {-0.700f, 0.090f}, {-0.630f, 0.106f}, {-0.552f, 0.152f}};
  auto reach = [](float z, float y) {
    float t = clampf((z + 1.19f) / 0.64f, 0, 1);
    return mixf(0.858f, 0.722f, t) + 0.030f * std::sin(clampf((y - 0.08f) / 0.36f, 0, 1) * kPi) * t - 0.020f * smooth(0.25f, 0.44f, y);
  };
  panel(mesh, 26, 48, 0.009f, kBoard, [&](float u, float v) {
    float z = mixf(-1.100f, -0.552f, u);
    float y = mixf(table(base, z), table(roof, z), v);
    return V3{side * reach(z, y), y, z};
  });
  panel(mesh, 26, 10, 0.013f, kBoard, [&](float u, float v) {
    float y = mixf(0.082f, 0.432f, v), corner = std::pow(std::fabs(v * 2.0f - 1.0f), 8.0f) * 0.022f;
    float z = mixf(-1.190f + corner, -1.108f, u);
    return V3{side * (reach(z, y) + 0.012f - 0.016f * u), y, z};
  });
  panel(mesh, 26, 26, 0.009f, kCarbon, [&](float u, float v) {
    float z = mixf(-1.160f, -0.560f, v);
    float outer = reach(z, 0.09f) + 0.020f * std::sin(v * kPi);
    return V3{side * mixf(0.300f + 0.10f * v, outer, u), 0.082f + 0.012f * std::sin(u * kPi), z};
  });
  for (int i = 0; i < 4; i++) {
    float y = 0.150f + 0.066f * float(i);
    wing(mesh, 16, 0.08f, 0.06f, kCarbon, kCarbon, [&](float v, V3& lead, float& chord, float& pitch) {
      lead = {side * mixf(0.560f, 0.790f, v), y + 0.010f * v, -0.900f + 0.040f * i - 0.140f * v};
      chord = mixf(0.200f, 0.230f, v) - 0.016f * float(i);
      pitch = 0.20f;
    });
  }
  V3 stay[2] = {{side * 0.800f, 0.420f, -1.080f}, {side * 0.250f, 0.500f, -1.020f}};
  tube(mesh, stay, 2, 0.016f, 0.005f, {0, 0, 1}, kCarbon, 1, 12);
  panel(mesh, 26, 20, 0.010f, kCarbon, [&](float u, float v) {
    float z = mixf(mixf(-1.392f, -1.488f, std::pow(v, 1.6f)), -1.060f, u);
    float x = mixf(mixf(0.085f, 0.120f, v), mixf(0.330f, 0.205f, v), smooth(0.0f, 1.0f, u));
    return V3{side * x, mixf(0.068f, 0.300f, v), z};
  });
}

void build_floor(Mesh& mesh) {
  panel(mesh, 150, 72, 0.018f, kCarbon, [](float u, float v) {
    float z = mixf(-1.10f, 1.32f, v);
    float across = (u - 0.5f) * 2.0f;
    float w = floor_half_width(z);
    float edge = smooth(0.86f, 1.0f, std::fabs(across));
    float roll = 0.030f * edge * smooth(-0.5f, 0.1f, z) - 0.012f * smooth(0.95f, 1.0f, std::fabs(across));
    return V3{across * w, 0.076f + roll, z};
  });
  panel(mesh, 40, 16, 0.022f, kCarbon, [](float u, float v) {
    float z = mixf(-1.400f, -1.05f, v);
    float w = mixf(0.110f, 0.330f, std::sqrt(smooth(-1.42f, -1.05f, z)));
    return V3{(u - 0.5f) * 2.0f * w, 0.070f + 0.010f * (1.0f - v), z};
  });
  block(mesh, {0, 0.048f, -0.10f}, {0.150f, 0.008f, 1.28f}, 0.0f, kDark);
  panel(mesh, 40, 48, 0.014f, kCarbon, [](float u, float v) {
    float z = mixf(1.30f, 2.010f, v);
    float across = (u - 0.5f) * 2.0f;
    float w = mixf(0.555f, 0.500f, smooth(0.0f, 0.5f, v));
    float arch = 1.0f - 0.22f * smooth(0.72f, 1.0f, std::fabs(across));
    return V3{across * w, 0.076f + 0.235f * std::pow(v, 1.45f) * arch, z};
  });
  panel(mesh, 3, 48, 0.006f, kCarbon, [](float u, float v) {
    float across = (u - 0.5f) * 2.0f;
    float arch = 1.0f - 0.22f * smooth(0.72f, 1.0f, std::fabs(across));
    return V3{across * 0.500f, 0.076f + 0.235f * arch + 0.026f * v, 2.012f + 0.004f * v};
  });
  for (float x : {-0.500f, -0.330f, -0.175f, 0.175f, 0.330f, 0.500f}) {
    panel(mesh, 12, 28, 0.007f, kCarbon, [&](float u, float v) {
      float z = mixf(1.31f, 2.040f, u);
      float t = clampf((z - 1.30f) / 0.710f, 0, 1);
      float roof = 0.076f + 0.235f * std::pow(t, 1.45f) * (std::fabs(x) > 0.45f ? 0.80f : 0.97f);
      float low = 0.050f + 0.060f * t * t;
      return V3{x * mixf(1.06f, 1.0f, t), mixf(low, std::fmax(roof, low + 0.002f), v), z};
    });
  }
  for (float side : {-1.0f, 1.0f}) {
    build_board(mesh, side);
    panel(mesh, 8, 60, 0.006f, kCarbon, [&](float u, float v) {
      float z = mixf(-0.42f, 0.98f, u);
      return V3{side * (floor_half_width(z) - 0.012f + 0.012f * v), mixf(0.086f, 0.128f, v), z};
    });
    for (int i = 0; i < 3; i++) {
      panel(mesh, 8, 14, 0.005f, kCarbon, [&](float u, float v) {
        float z = mixf(0.86f + 0.07f * i, 1.10f + 0.03f * i, u);
        return V3{side * (0.690f - 0.052f * i - 0.040f * u), mixf(0.082f, 0.150f + 0.040f * u, v), z};
      });
    }
    panel(mesh, 14, 18, 0.006f, kCarbon, [&](float u, float v) {
      float z = mixf(0.900f, 1.190f, u);
      return V3{side * mixf(0.520f, 0.430f, v), mixf(0.080f, mixf(0.180f, 0.300f, u), v), z};
    });
    V3 stay[2] = {{side * 0.700f, 0.104f, 0.62f}, {side * 0.500f, 0.300f, 0.56f}};
    tube(mesh, stay, 2, 0.0045f, 0.0045f, {0, 0, 1}, kCarbon, 1, 10);
  }
}

struct WingLine {
  V3 lead;
  float chord, pitch;
};

WingLine front_wing_line(int element, float t) {
  float sweep = 0.140f * t * t;
  float hump = std::sin(clampf(t * 1.06f, 0, 1) * kPi);
  float spoon = 1.0f - smooth(0.06f, 0.42f, t);
  float outer = smooth(0.60f, 1.0f, t);
  WingLine line;
  if (element == 0) {
    line.lead = {0, 0.092f + 0.030f * spoon + 0.016f * hump + 0.016f * outer, -3.058f + sweep};
    line.chord = 0.262f - 0.020f * outer;
    line.pitch = 0.060f + 0.05f * hump;
  } else if (element == 1) {
    line.lead = {0, 0.126f + 0.028f * spoon + 0.034f * hump + 0.014f * outer, -2.822f + sweep * 0.80f};
    line.chord = 0.190f - 0.012f * outer - 0.030f * spoon;
    line.pitch = 0.250f + 0.10f * hump;
  } else {
    line.lead = {0, 0.182f + 0.024f * spoon + 0.060f * hump + 0.014f * outer, -2.664f + sweep * 0.62f};
    line.chord = 0.196f - 0.010f * outer - 0.060f * spoon;
    line.pitch = 0.400f + 0.12f * hump;
  }
  return line;
}

void pipe(Mesh& mesh, V3 a, V3 b, float outer, float inner) {
  V3 along = normalize(b - a), wide{1, 0, 0}, tall = cross(along, wide);
  const V2 line[] = {{0, outer}, {1, outer}, {1, inner}, {0.05f, inner * 0.94f}};
  for (int part = 0; part < 3; part++) {
    Part piece(mesh, 50.0f);
    grid(
        mesh, part == 1 ? 1 : 8, 48,
        [&](float u, float v) {
          V2 from = line[part], to = line[part + 1];
          float r = mixf(from.y, to.y, v), angle = -u * kTau;
          return mix(a, b, mixf(from.x, to.x, v)) + wide * (std::cos(angle) * r) + tall * (std::sin(angle) * r);
        },
        [&](V3, float, float) { return uint32_t(part == 2 ? kDark : kMetal); });
  }
}

void build_front_wing(Mesh& mesh) {
  constexpr float kSpan = 0.625f;
  wing(mesh, 110, 0.100f, 0.060f, kPaint, kCarbon, [&](float v, V3& lead, float& chord, float& pitch) {
    float x = mixf(-kSpan, kSpan, v);
    WingLine line = front_wing_line(0, std::fabs(x) / kSpan);
    lead = line.lead + V3{x, 0, 0};
    chord = line.chord;
    pitch = line.pitch;
  });
  static const V2 crest[] = {{-2.902f, 0.095f}, {-2.893f, 0.165f}, {-2.880f, 0.203f}, {-2.850f, 0.256f}, {-2.774f, 0.295f},
                             {-2.660f, 0.338f}, {-2.500f, 0.373f}, {-2.300f, 0.377f}, {-2.215f, 0.366f}};
  for (float side : {-1.0f, 1.0f}) {
    for (int element = 1; element < 3; element++) {
      wing(mesh, 70, 0.075f, 0.062f, kPaint, kCarbon, [&](float v, V3& lead, float& chord, float& pitch) {
        float x = mixf(element == 1 ? 0.086f : 0.108f, kSpan, v);
        WingLine line = front_wing_line(element, x / kSpan);
        lead = line.lead + V3{side * x, 0, 0};
        chord = line.chord;
        pitch = line.pitch;
      });
    }
    {
      Part part(mesh, 60.0f);
      auto position = [&](float u, float v) {
        float a = u * kTau;
        float chord = mixf(0.085f, 0.105f, v);
        float z = mixf(-2.930f, -2.860f, v) + 0.012f * std::sin(v * kPi) + 0.130f * g_shape.second_mount;
        return V3{side * (mixf(0.074f, 0.066f, v) + 0.0065f * std::sin(a) * (1.0f + 0.8f * std::pow(std::fabs(v - 0.5f) * 2, 6.0f))),
                  mixf(0.128f + 0.030f * g_shape.second_mount, 0.236f + g_shape.nose_lift, v), z + chord * std::cos(a)};
      };
      grid(mesh, 24, 32, position, [](V3, float, float) { return uint32_t(kCarbon); });
    }
    for (float x : {0.230f, 0.430f}) {
      WingLine middle = front_wing_line(1, x / kSpan), high = front_wing_line(2, x / kSpan);
      V3 a = middle.lead + V3{side * x, 0.022f, 0.060f}, b = high.lead + V3{side * x, 0.050f, 0.075f};
      pebble(mesh, mix(a, b, 0.5f), {0.010f, 0.016f, 0.100f}, 2.2f, 18, kCarbon);
    }
    panel(mesh, 30, 56, 0.010f, kPlate, [&](float u, float v) {
      float z = mixf(-2.902f, -2.215f, u);
      float top = table(crest, z);
      float y = mixf(0.078f, top, v);
      float bow = 0.026f * std::sin(v * kPi * 0.9f) * (0.35f + 0.65f * u) + 0.034f * u * u * (1.0f - 0.4f * v);
      return V3{side * (kSpan - 0.002f + bow), y, z};
    });
    panel(mesh, 34, 40, 0.009f, kCarbon, [&](float u, float v) {
      float z = mixf(-2.835f + 0.055f * v, -2.205f, u);
      float outer = mixf(0.862f, 0.892f, u);
      float x = mixf(kSpan + 0.010f, outer, v);
      float arch = 0.052f * std::sin(clampf(v * 0.72f, 0, 1) * kPi) * smooth(0.0f, 0.5f, u);
      float lip = 0.030f * smooth(0.82f, 1.0f, v);
      return V3{side * x, 0.086f + arch - lip * 0.6f + 0.030f * smooth(0.55f, 1.0f, u) * v, z};
    });
    panel(mesh, 8, 40, 0.006f, kCarbon, [&](float u, float v) {
      float z = mixf(-2.775f, -2.215f, u);
      float outer = mixf(0.862f, 0.892f, u);
      return V3{side * (outer - 0.010f * (1.0f - v)), mixf(0.092f, 0.120f + 0.040f * smooth(0.0f, 0.6f, u), v), z};
    });
    wing(mesh, 18, 0.07f, 0.09f, kCarbon, kCarbon, [&](float v, V3& lead, float& chord, float& pitch) {
      lead = {side * mixf(0.630f, 0.742f, v), 0.290f + 0.010f * v, mixf(-2.790f, -2.700f, v)};
      chord = mixf(0.210f, 0.120f, v);
      pitch = 0.22f;
    });
    pebble(mesh, {side * 0.176f, 0.392f, -2.560f}, {0.017f, 0.017f, 0.044f}, 2.6f, 16, kCarbon);
    arm(mesh, {side * 0.174f, 0.390f, -2.560f}, {side * 0.112f, 0.380f, -2.550f}, 0.034f, 0.008f, 0.0f, kCarbon);
    bolt(mesh, {side * 0.176f, 0.392f, -2.604f}, {0, 0, 1}, 0.010f, 0.002f, kLens);
  }
}

void build_rear_wing(Mesh& mesh) {
  constexpr float kHalf = 0.558f;
  struct Element {
    float y, z, chord, pitch, thickness, camber;
    uint32_t top, bottom;
  };
  const Element elements[] = {{0.806f, 1.748f, 0.300f, 0.110f, 0.100f, 0.085f, kPaint, kCarbon},
                              {0.850f, 2.030f, 0.170f, 0.300f, 0.080f, 0.070f, kPaint, kPaint},
                              {0.902f, 2.178f, 0.150f, 0.460f, 0.075f, 0.060f, kPaint, kPaint}};
  for (const Element& e : elements) {
    wing(mesh, 88, e.thickness, e.camber, e.top, e.bottom, [&](float v, V3& lead, float& chord, float& pitch) {
      float t = v * 2 - 1, tip = smooth(0.62f, 1.0f, std::fabs(t));
      lead = {t * kHalf, e.y + 0.012f * std::cos(t * kPi) - 0.004f * tip, e.z + 0.012f * tip};
      chord = e.chord - 0.010f * tip;
      pitch = e.pitch * (1.0f - 0.10f * tip);
    });
  }
  static const V2 front[] = {{0.410f, 1.950f}, {0.550f, 1.930f}, {0.650f, 1.878f}, {0.710f, 1.775f}, {0.760f, 1.732f},
                             {0.900f, 1.727f}, {0.945f, 1.738f}, {0.972f, 1.775f}, {0.983f, 1.850f}};
  static const V2 back[] = {{0.410f, 2.158f}, {0.670f, 2.284f}, {0.790f, 2.330f}, {0.850f, 2.337f}, {0.983f, 2.337f}};
  for (float side : {-1.0f, 1.0f}) {
    panel(mesh, 64, 48, 0.011f, kPlate, [&](float u, float v) {
      float y = mixf(0.410f, 0.983f, v);
      float z = mixf(table(front, y), table(back, y), u);
      float x = mixf(0.476f, kHalf + 0.004f, smooth(0.0f, 0.52f, v));
      return V3{side * x, y, z};
    });
    block(mesh, {side * (kHalf + 0.004f), 0.874f, 2.340f}, {0.006f, 0.070f, 0.004f}, 0.0f, kRainLight);
    float apart = g_shape.single_pylon > 0.5f ? 0.0f : side * 0.082f;
    if (side > 0 || apart != 0.0f) {
      V3 pylon[6] = {{apart, 0.420f, 1.880f}, {apart, 0.580f, 1.812f}, {apart, 0.740f, 1.732f},
                     {apart, 0.850f, 1.722f}, {apart, 0.886f, 1.786f}, {apart, 0.822f, 1.830f}};
      tube(mesh, pylon, 6, 0.032f, 0.0055f, {0, 0, 1}, kCarbon, 60, 20);
    }
  }
  pebble(mesh, {0, 0.964f, 2.060f}, {0.026f, 0.030f, 0.120f}, 2.3f, 24, kCarbon);
  V3 rod[2] = {{0, 0.930f, 2.150f}, {0, 0.965f, 2.250f}};
  tube(mesh, rod, 2, 0.008f, 0.008f, {1, 0, 0}, kMetal, 1, 12);
  pipe(mesh, {0, 0.470f, 1.440f}, {0, 0.500f, 1.980f}, 0.054f, 0.050f);
  for (float side : {-1.0f, 1.0f}) {
    pipe(mesh, {side * 0.072f, 0.446f, 1.540f}, {side * 0.070f, 0.468f, 1.930f}, 0.017f, 0.0145f);
  }
  pebble(mesh, {0, 0.352f, 2.262f}, {0.050f, 0.056f, 0.044f}, 7.0f, 30, kDark);
  panel(mesh, 1, 1, 0.003f, kRainLight, [](float u, float v) {
    return V3{(u - 0.5f) * 0.070f, mixf(0.308f, 0.396f, v), 2.3075f};
  });
}

void build_suspension(Mesh& mesh) {
  for (float side : {-1.0f, 1.0f}) {
    auto at = [&](float x, float y, float z) { return V3{side * x, y, z}; };
    auto link = [&](V3 hub, V3 aim, float chord, float thickness, float flare) {
      V3 toward = normalize(aim - hub);
      V3 root = drop_onto(body_field, hub, toward, length(aim - hub));
      arm(mesh, hub, root + toward * 0.012f, chord, thickness, flare, kCarbon);
    };
    float z = kFrontAxle;
    float dive = 0.055f * g_shape.anti_dive;
    link(at(0.640f, 0.512f, z - 0.030f), at(0.030f, 0.418f + dive * 0.4f, z - 0.270f), 0.082f, 0.017f, 0.45f);
    link(at(0.640f, 0.512f, z + 0.030f), at(0.030f, 0.545f - dive * 1.6f, z + 0.330f), 0.080f, 0.017f, 0.45f);
    link(at(0.640f, 0.215f, z - 0.030f), at(0.050f, 0.300f, z - 0.330f), 0.085f, 0.017f, 0.45f);
    link(at(0.640f, 0.215f, z + 0.030f), at(0.050f, 0.300f, z + 0.340f), 0.085f, 0.017f, 0.45f);
    if (g_shape.pullrod > 0.5f) {
      link(at(0.600f, 0.490f, z + 0.005f), at(0.020f, 0.300f, z + 0.060f), 0.046f, 0.022f, 0.50f);
    } else {
      link(at(0.600f, 0.235f, z + 0.010f), at(0.030f, 0.520f, z + 0.040f), 0.046f, 0.022f, 0.50f);
    }
    link(at(0.645f, 0.420f, z - 0.120f), at(0.050f, 0.430f, z - 0.215f), 0.052f, 0.016f, 0.40f);
    z = kRearAxle;
    link(at(0.560f, 0.495f, z - 0.020f), at(0.000f, 0.440f, z - 0.330f), 0.085f, 0.018f, 0.50f);
    link(at(0.560f, 0.495f, z + 0.045f), at(0.000f, 0.330f, z + 0.330f), 0.080f, 0.018f, 0.50f);
    link(at(0.560f, 0.225f, z - 0.020f), at(0.000f, 0.250f, z - 0.360f), 0.090f, 0.018f, 0.40f);
    link(at(0.560f, 0.225f, z + 0.045f), at(0.000f, 0.260f, z + 0.350f), 0.085f, 0.018f, 0.40f);
    link(at(0.560f, 0.260f, z + 0.110f), at(0.000f, 0.280f, z + 0.200f), 0.050f, 0.016f, 0.40f);
    if (g_shape.pullrod > 0.5f) {
      link(at(0.555f, 0.440f, z + 0.010f), at(0.000f, 0.250f, z - 0.050f), 0.044f, 0.022f, 0.50f);
    } else {
      link(at(0.555f, 0.250f, z + 0.010f), at(0.000f, 0.400f, z - 0.060f), 0.044f, 0.022f, 0.50f);
    }
    link(at(0.560f, 0.360f, z), at(0.000f, 0.335f, z), 0.100f, 0.048f, 0.30f);
    for (int i = 0; i < 5; i++) {
      wing(mesh, 10, 0.07f, 0.08f, kCarbon, kCarbon, [&](float v, V3& lead, float& chord, float& pitch) {
        lead = {side * mixf(0.485f, 0.560f, v), 0.155f + 0.082f * float(i), z + 0.115f + 0.03f * std::sin(i * 0.8f)};
        chord = 0.120f;
        pitch = 0.30f;
      });
    }
    V3 hose[4] = {at(0.600f, 0.505f, kFrontAxle + 0.040f), at(0.460f, 0.548f, kFrontAxle + 0.110f), at(0.300f, 0.548f, kFrontAxle + 0.170f),
                  at(0.165f, 0.535f, kFrontAxle + 0.210f)};
    tube(mesh, hose, 4, 0.005f, 0.005f, {0, 0, 1}, kDark, 24, 8);
  }
}

void build_details(Mesh& mesh) {
  static const V2 ridge[] = {{0.150f, 1.044f}, {0.370f, 1.034f}, {0.610f, 1.001f}, {0.780f, 0.974f},
                             {0.950f, 0.941f}, {1.120f, 0.916f}, {1.280f, 0.904f}, {1.400f, 0.899f}};
  panel(mesh, 22, 96, 0.012f, kPaint, [](float u, float v) {
    float crown = mixf(g_shape.fin_start, 1.400f, u);
    float high = table(ridge, crown) + 0.30f * (g_shape.fin_height - 1.0f) * smooth(0.30f, 1.20f, crown) - 0.045f * g_shape.fin_step * smooth(1.045f, 1.060f, crown);
    float foot = mixf(g_shape.fin_start, 1.475f, u);
    float low = drop_onto(body_field, {0, 1.10f, foot}, {0, -1, 0}, 0.8f).y - 0.020f;
    return V3{0.0f, mixf(low, std::fmax(high, low + 0.004f), v), mixf(foot, crown, v)};
  });
  for (float side : {-1.0f, 1.0f}) {
    for (int i = 0; i < 9; i++) {
      float z = 0.280f + 0.068f * float(i);
      float centre = pod_middle(z, 0.02f);
      float reach = (pod_middle(z, 0.36f) - centre) * 2.0f;
      bool steep = false;
      for (float u : {-0.5f, 0.0f, 0.5f}) {
        V3 hit = drop_onto(body_field, {side * (centre + u * reach), 0.90f, z}, {0, -1, 0}, 0.7f);
        steep = steep || normalize(field_normal(body_field, hit, 0.004f)).y < 0.74f;
      }
      if (steep) continue;
      auto strip = [&](float lift_front, float lift_back, float shift, uint32_t material) {
        panel(mesh, 3, 14, 0.0022f, material, [&](float u, float v) {
          float x = centre + (u - 0.5f) * reach;
          float ends = std::fmax(std::sin(clampf(u, 0, 1) * kPi), 0.0f);
          float zz = z + shift + (v - 0.5f) * (material == kDark ? 0.030f : 0.034f) + 0.030f * (u - 0.5f);
          V3 hit = drop_onto(body_field, {side * x, 0.90f, zz}, {0, -1, 0}, 0.7f);
          V3 n = normalize(field_normal(body_field, hit, 0.004f));
          return hit + n * (0.0014f + mixf(lift_front, lift_back, v) * std::sqrt(ends));
        });
      };
      strip(0.0004f, 0.0120f, -0.016f, kPaint);
      strip(0.0005f, 0.0005f, 0.011f, kDark);
    }
    pebble(mesh, {side * 0.585f, 0.722f, -0.850f}, {0.104f, 0.036f, 0.052f}, 4.0f, 34, kHousing);
    block(mesh, {side * 0.585f, 0.722f, -0.797f}, {0.090f, 0.026f, 0.003f}, 0.03f, kMirror);
    auto stay = [&](V3 from, V3 aim, float chord, float thickness) {
      V3 toward = normalize(aim - from);
      arm(mesh, from, drop_onto(body_field, from, toward, 0.9f) + toward * 0.010f, chord, thickness, 0.3f, kCarbon);
    };
    stay({side * 0.530f, 0.706f, -0.846f}, {side * 0.220f, 0.600f, -0.760f}, 0.050f, 0.008f);
    stay({side * 0.610f, 0.694f, -0.836f}, {side * 0.520f, 0.520f, -0.500f}, 0.026f, 0.008f);
    V3 mast[2] = {{side * 0.050f, 0.650f, -1.420f}, {side * 0.050f, 0.700f, -1.410f}};
    tube(mesh, mast, 2, 0.008f, 0.0018f, {0, 0, 1}, kDark, 1, 12);
  }
  strut(mesh, {0, 0.640f, -1.560f}, {0, 0.745f, -1.570f}, 0.007f, 0.003f, kCarbon);
  V3 pitot[2] = {{0, 0.745f, -1.560f}, {0, 0.745f, -1.640f}};
  tube(mesh, pitot, 2, 0.0032f, 0.0032f, {1, 0, 0}, kMetal, 1, 12);
  arm(mesh, {0, 1.118f, 0.015f}, {0, 1.036f, 0.025f}, 0.150f, 0.052f, 0.25f, kDark);
  pebble(mesh, {0, 1.128f, 0.025f}, {0.046f, 0.028f, 0.092f}, 3.4f, 30, kDark);
  pebble(mesh, {0, 1.150f, 0.030f}, {0.112f, 0.011f, 0.078f}, 3.6f, 34, kAccent);
  for (float x : {-0.024f, 0.024f}) bolt(mesh, {x, 1.128f, -0.066f}, {0, 0, 1}, 0.011f, 0.003f, kLens);
  for (float z : {-0.030f, 0.070f}) strut(mesh, {0, 1.156f, z}, {0, 1.178f, z - 0.004f}, 0.007f, 0.003f, kDark);
  panel(mesh, 1, 1, 0.002f, kScreen, [](float u, float v) {
    float y = mixf(0.572f, 0.622f, v);
    return V3{(u - 0.5f) * 0.108f, y, -0.6685f - (y - 0.575f) * 0.35f};
  });
  for (int i = 0; i < 16; i++) {
    float column = float(i % 4) - 1.5f;
    float x = i < 8 ? (column < 0 ? -0.078f : 0.078f) + std::fmod(float(i), 2.0f) * 0.022f - 0.011f : column * 0.026f;
    float y = i < 8 ? 0.612f - 0.024f * float(i / 4) : 0.552f - 0.024f * float((i - 8) / 4);
    float zz = -0.6660f - (y - 0.575f) * 0.35f;
    bolt(mesh, {x, y, zz}, normalize(V3{0, 0.33f, 1}), i % 5 == 0 ? 0.0085f : 0.0060f, 0.005f, i % 5 == 0 ? kMetal : kButton);
  }
  for (float side : {-1.0f, 1.0f}) {
    V3 strap[5] = {{side * 0.070f, 0.602f, -0.170f}, {side * 0.076f, 0.610f, -0.260f}, {side * 0.074f, 0.570f, -0.345f},
                   {side * 0.062f, 0.480f, -0.385f}, {side * 0.040f, 0.400f, -0.400f}};
    tube(mesh, strap, 5, 0.026f, 0.003f, {1, 0, 0}, kAccent, 30, 12);
  }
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
  constexpr int kProfile = 97;
  V2 tyre[kProfile];
  for (int i = 0; i < kProfile; i++) {
    float t = float(i) / (kProfile - 1) * 2 - 1;
    float a = std::fabs(t), sign = t < 0 ? -1.0f : 1.0f;
    float axial, radius;
    if (a < 0.40f) {
      float q = a / 0.40f;
      axial = q * (h - 0.046f);
      radius = 0.3550f - 0.0045f * q * q * q;
    } else {
      float b = (a - 0.40f) / 0.60f;
      float turn = clampf(b / 0.36f, 0, 1) * kPi * 0.5f;
      float fall = clampf((b - 0.36f) / 0.64f, 0, 1);
      axial = h - 0.046f + 0.040f * std::sin(turn) + 0.006f * std::sin(fall * kPi) - 0.020f * fall * fall;
      radius = 0.3505f - 0.034f * (1.0f - std::cos(turn)) - (0.3165f - 0.2400f) * fall;
    }
    tyre[i] = {sign * axial, radius};
  }
  lathe(mesh, 96, 160, 60.0f, kTyre, [&](float v) { return polyline(tyre, kProfile, v); });

  float face = side * (h - 0.046f);
  const V2 ring[] = {{side * (h - 0.034f), 0.2480f}, {side * (h - 0.0225f), 0.2465f}, {side * (h - 0.0190f), 0.2430f}, {side * (h - 0.0200f), 0.2380f},
                     {side * (h - 0.0232f), 0.2320f}, {side * (h - 0.0275f), 0.2200f}, {side * (h - 0.0300f), 0.2040f}, {side * (h - 0.0290f), 0.1860f},
                     {side * (h - 0.0262f), 0.1700f}, {side * (h - 0.0255f), 0.1610f}, {side * (h - 0.0290f), 0.1560f}};
  lathe(mesh, 60, 144, 32.0f, kRing, [&](float v) { return polyline(ring, 11, v); });
  const V2 inner[] = {{side * (h - 0.029f), 0.1560f}, {side * (h - 0.098f), 0.1590f}, {side * (h - 0.104f), 0.2100f}, {0, 0.2190f}, {-side * (h - 0.050f), 0.2210f}, {-side * (h - 0.026f), 0.2400f}};
  lathe(mesh, 15, 96, 40.0f, kRim, [&](float v) { return polyline(inner, 6, v); });

  constexpr int kSpokes = 6;
  for (int i = 0; i < kSpokes * 2; i++) {
    float turn = (float(i / 2) + 0.5f) / kSpokes * kTau, hand = i % 2 ? 1.0f : -1.0f;
    V3 radial{0, std::sin(turn), std::cos(turn)}, across{0, std::cos(turn), -std::sin(turn)};
    Part part(mesh, 42.0f);
    grid(
        mesh, 22, 16,
        [&](float u, float v) {
          float r = mixf(0.034f, 0.1610f, v);
          float flare = 1.0f + 0.7f * smooth(0.20f, 0.0f, v) + 0.6f * smooth(0.84f, 1.0f, v);
          float x = std::cos(u * kTau), y = std::sin(u * kTau);
          float off = hand * (0.0165f + 0.010f * smooth(0.55f, 1.0f, v)) + signed_power(x, 0.55f) * 0.0068f * flare;
          float out = signed_power(y, 0.7f) * 0.0110f;
          float dish = 0.022f + 0.012f * smooth(0.0f, 0.5f, v);
          return radial * r + across * off + V3{face - side * (dish + 0.0110f) + side * out, 0, 0};
        },
        [&](V3, float, float) { return uint32_t(kSpoke); });
  }
  const V2 veil[] = {{face - side * 0.030f, 0.1600f}, {face - side * 0.032f, 0.0400f}};
  lathe(mesh, 24, 96, 40.0f, kBlur, [&](float v) { return polyline(veil, 2, v); });
  const V2 cover[] = {{side * (h - 0.0595f), 0.1640f}, {side * (h - 0.0585f), 0.1500f}, {side * (h - 0.0560f), 0.0900f}, {side * (h - 0.0540f), 0.0480f}, {side * (h - 0.0600f), 0.0400f}};
  lathe(mesh, 24, 96, 40.0f, kCover, [&](float v) { return polyline(cover, 5, v); });
  const V2 hub[] = {{face - side * 0.030f, 0.0440f}, {face - side * 0.012f, 0.0430f}, {face - side * 0.009f, 0.0400f},
                    {face - side * 0.012f, 0.0360f}, {face - side * 0.030f, 0.0340f}};
  lathe(mesh, 20, 72, 30.0f, kMetal, [&](float v) { return polyline(hub, 5, v); });
  {
    Part part(mesh, 25.0f);
    grid(
        mesh, 6, 120,
        [&](float u, float v) {
          const float x[7] = {-0.036f, 0.002f, 0.010f, 0.012f, 0.010f, -0.004f, -0.022f};
          const float r[7] = {0.0330f, 0.0330f, 0.0300f, 0.0250f, 0.0190f, 0.0150f, 0.0140f};
          int k = int(v * 6.0f + 0.5f);
          float a = u * kTau;
          float teeth = k >= 1 && k <= 3 ? 0.0030f * (std::fmod(u * 10.0f, 1.0f) < 0.5f ? 1.0f : -1.0f) : 0.0f;
          float rr = r[k] + teeth;
          return V3{face + side * x[k], rr * std::sin(a), rr * std::cos(a)};
        },
        [](V3, float, float) { return uint32_t(kNut); });
  }
  V3 bore[2] = {{face - side * 0.030f, 0, 0}, {face - side * 0.022f, 0, 0}};
  tube(mesh, bore, 2, 0.015f, 0.015f, {0, 0, 1}, kDark, 1, 32);
  V3 disc[2] = {{face - side * 0.130f, 0, 0}, {face - side * 0.098f, 0, 0}};
  tube(mesh, disc, 2, 0.164f, 0.164f, {0, 0, 1}, kBrake, 1, 96);
  V3 drum[2] = {{-side * (h - 0.070f), 0, 0}, {face - side * 0.150f, 0, 0}};
  tube(mesh, drum, 2, 0.208f, 0.208f, {0, 0, 1}, kDark, 1, 72);
}

float corner_field(V3 p) {
  float x = std::fabs(p.x);
  bool front = p.z < 0.0f;
  float axle = front ? kFrontAxle : kRearAxle;
  float inner = front ? 0.612f : 0.528f, outer = front ? 0.730f : 0.650f;
  float dy = p.y - kHub, dz = p.z - axle;
  float r = std::sqrt(dy * dy + dz * dz);
  float barrel = smooth_max(r - 0.206f, std::fabs(x - (inner + outer) * 0.5f) - (outer - inner) * 0.5f, 0.018f);
  float dish = std::sqrt((x - inner + 0.004f) * (x - inner + 0.004f) + r * r * 0.05f) - 0.034f;
  float d = smooth_max(barrel, -std::fmax(dish, r - 0.150f), 0.014f);
  V3 q{x, p.y, p.z};
  float mouth = front ? 0.455f : 0.450f;
  V3 a{inner + 0.012f, mouth, axle - 0.272f}, b{inner + 0.050f, mouth - 0.035f, axle - 0.080f};
  V3 s{q.x, a.y + (q.y - a.y) * 0.52f, q.z};
  float scoop = capsule_distance(s, a, b, 0.044f, 0.070f);
  scoop = smooth_max(scoop, axle - 0.268f - p.z, 0.010f);
  d = smooth_min(d, scoop, 0.040f);
  float throat = capsule_distance(s, a - V3{0, 0, 0.1f}, b - V3{0, 0, 0.030f}, 0.035f, 0.038f);
  d = smooth_max(d, -throat, 0.006f);
  float upright = ellipsoid_distance(q, {inner + 0.010f, kHub, axle}, {0.052f, 0.190f, 0.085f});
  return smooth_min(d, upright, 0.030f);
}

float corner_mask(V3 p) {
  float x = std::fabs(p.x);
  float axle = p.z < 0.0f ? kFrontAxle : kRearAxle;
  float inner = p.z < 0.0f ? 0.612f : 0.528f;
  float mouth = p.z < 0.0f ? 0.455f : 0.450f;
  V3 a{inner + 0.012f, mouth, axle - 0.272f}, b{inner + 0.050f, mouth - 0.035f, axle - 0.080f};
  V3 s{x, a.y + (p.y - a.y) * 0.52f, p.z};
  return 0.003f - capsule_distance(s, a - V3{0, 0, 0.1f}, b - V3{0, 0, 0.030f}, 0.035f, 0.038f);
}

float wheel_grip_field(V3 p) {
  V3 q{std::fabs(p.x), p.y - 0.575f, p.z + 0.680f + (p.y - 0.575f) * 0.35f};
  float plate = box_distance(q, {0, 0, 0}, {0.112f, 0.070f, 0.013f}, 0.012f);
  float grip = capsule_distance(q, {0.128f, 0.058f, 0.002f}, {0.120f, -0.058f, 0.002f}, 0.0165f, 0.0165f);
  float top = capsule_distance(q, {0.060f, 0.074f, 0}, {0.126f, 0.062f, 0.002f}, 0.012f, 0.015f);
  float d = smooth_min(smooth_min(plate, grip, 0.020f), top, 0.014f);
  float hole = capsule_distance({q.x, q.y, 0}, {0.098f, 0.026f, 0}, {0.096f, -0.026f, 0}, 0.011f, 0.011f);
  return smooth_max(d, -hole, 0.006f);
}

float headrest_field(V3 p) {
  auto ring = [&](float middle, float half, float wide, float power) {
    float a = std::fabs(p.x) / wide, b = (p.z - middle) / half;
    float ratio = std::pow(std::pow(a, power) + std::pow(std::fabs(b), power), 1.0f / power);
    float reach = std::sqrt(p.x * p.x + (p.z - middle) * (p.z - middle));
    return ratio < 1e-3f ? -wide : std::fmax(reach * (1.0f - 1.0f / ratio), -wide);
  };
  float outer = ring(-0.455f, 0.355f, 0.222f, 2.7f), inner = ring(-0.445f, 0.290f, 0.146f, 3.0f);
  float top = 0.660f + 0.075f * smooth(-0.46f, -0.14f, p.z);
  float d = std::fmax(outer + 0.003f, 0.480f - p.y);
  d = smooth_max(d, p.y - top, 0.024f);
  d = smooth_max(d, -inner, 0.030f);
  return smooth_max(d, -0.660f - p.z, 0.030f);
}

struct Piece {
  Field field, mask;
  V3 low, high;
  uint32_t material;
  float fineness;
};

const Piece kPieces[] = {
    {body_field, body_mask, {-0.80f, 0.030f, -3.060f}, {0.80f, 1.080f, 2.260f}, kPaint, 1.0f},
    {helmet_field, helmet_mask, {-0.14f, 0.560f, -0.500f}, {0.14f, 0.920f, -0.100f}, kHelmet, 0.45f},
    {driver_field, nullptr, {-0.30f, 0.270f, -0.760f}, {0.30f, 0.690f, -0.090f}, kSuit, 0.80f},
    {corner_field, corner_mask, {-0.76f, 0.130f, -2.140f}, {0.76f, 0.600f, -1.580f}, kCarbon, 1.0f},
    {corner_field, corner_mask, {-0.68f, 0.130f, 1.250f}, {0.68f, 0.600f, 1.820f}, kCarbon, 1.0f},
    {wheel_grip_field, nullptr, {-0.17f, 0.470f, -0.760f}, {0.17f, 0.690f, -0.620f}, kDark, 0.55f},
    {headrest_field, nullptr, {-0.24f, 0.460f, -0.840f}, {0.24f, 0.770f, -0.060f}, kFoam, 1.0f},
};

}

extern "C" uint32_t apex_piece_count() { return sizeof(kPieces) / sizeof(kPieces[0]); }

extern "C" Mesh* apex_sculpt(uint32_t piece, float cell, uint32_t slab, uint32_t slabs) {
  Mesh* mesh = static_cast<Mesh*>(std::calloc(1, sizeof(Mesh)));
  const Piece& p = kPieces[piece];
  sculpt(*mesh, p.field, p.mask, p.low, p.high, cell * p.fineness, p.material, int(slab), int(slabs));
  return mesh;
}

extern "C" Mesh* apex_build_car(uint32_t part) {
  Mesh* mesh = static_cast<Mesh*>(std::calloc(1, sizeof(Mesh)));
  if (part == 0) build_floor(*mesh);
  if (part == 1) build_front_wing(*mesh);
  if (part == 2) build_rear_wing(*mesh);
  if (part == 3) build_suspension(*mesh);
  if (part == 4) build_details(*mesh);
  if (part >= 5) build_wheel(*mesh, part <= 6 ? 0.280f : 0.375f, part % 2 == 1 ? -1.0f : 1.0f);
  return mesh;
}

extern "C" void apex_free_mesh(Mesh* mesh) {
  if (!mesh) return;
  std::free(mesh->vertices);
  std::free(mesh->indices);
  std::free(mesh);
}
