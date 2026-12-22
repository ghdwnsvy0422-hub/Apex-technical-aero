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
constexpr float kHub = 0.360f;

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
  float w = mixf(0.300f, 0.715f, smooth(-0.92f, -0.42f, z));
  w = mixf(w, 0.735f, smooth(-0.2f, 0.7f, z));
  return mixf(w, 0.555f, smooth(1.00f, 1.20f, z));
}

void build_floor(Mesh& mesh) {
  panel(mesh, 150, 72, 0.016f, kCarbon, [](float u, float v) {
    float z = mixf(-0.92f, 1.32f, v);
    float across = (u - 0.5f) * 2.0f;
    float w = floor_half_width(z);
    float edge = smooth(0.86f, 1.0f, std::fabs(across));
    float mouth = 0.070f * (1.0f - smooth(-0.92f, -0.50f, z));
    float roll = 0.022f * edge * smooth(-0.4f, 0.1f, z) - 0.010f * smooth(0.95f, 1.0f, std::fabs(across));
    return V3{across * w, 0.060f + mouth + roll, z};
  });
  panel(mesh, 40, 16, 0.020f, kCarbon, [](float u, float v) {
    float z = mixf(-1.34f, -0.72f, v);
    float w = 0.200f * std::sqrt(smooth(-1.38f, -1.16f, z));
    return V3{(u - 0.5f) * 2.0f * w, 0.056f + 0.012f * (1.0f - v), z};
  });
  block(mesh, {0, 0.040f, 0.0f}, {0.150f, 0.008f, 1.30f}, 0.0f, kDark);
  panel(mesh, 40, 48, 0.014f, kCarbon, [](float u, float v) {
    float z = mixf(1.30f, 1.955f, v);
    float across = (u - 0.5f) * 2.0f;
    float w = mixf(0.555f, 0.500f, smooth(0.0f, 0.5f, v));
    float arch = 1.0f - 0.22f * smooth(0.72f, 1.0f, std::fabs(across));
    return V3{across * w, 0.060f + 0.245f * std::pow(v, 1.45f) * arch, z};
  });
  panel(mesh, 3, 48, 0.006f, kCarbon, [](float u, float v) {
    float across = (u - 0.5f) * 2.0f;
    float arch = 1.0f - 0.22f * smooth(0.72f, 1.0f, std::fabs(across));
    return V3{across * 0.500f, 0.060f + 0.245f * arch + 0.026f * v, 1.957f + 0.004f * v};
  });
  for (float x : {-0.500f, -0.330f, -0.175f, 0.175f, 0.330f, 0.500f}) {
    panel(mesh, 12, 28, 0.007f, kCarbon, [&](float u, float v) {
      float z = mixf(1.31f, 1.985f, u);
      float t = clampf((z - 1.30f) / 0.655f, 0, 1);
      float roof = 0.060f + 0.245f * std::pow(t, 1.45f) * (std::fabs(x) > 0.45f ? 0.80f : 0.97f);
      float low = 0.045f + 0.055f * t * t;
      return V3{x * mixf(1.06f, 1.0f, t), mixf(low, std::fmax(roof, low + 0.002f), v), z};
    });
  }
  for (float side : {-1.0f, 1.0f}) {
    panel(mesh, 26, 34, 0.009f, kCarbon, [&](float u, float v) {
      float front = mixf(-0.935f, -0.850f, v * v), back = mixf(-0.415f, -0.455f, v);
      float z = mixf(front, back, u);
      float bow = 0.030f * std::sin(v * kPi) - 0.060f * (1.0f - u) * (1.0f - u);
      return V3{side * (0.690f + bow), mixf(0.060f, mixf(0.330f, 0.385f, u), v), z};
    });
    for (int i = 0; i < 4; i++) {
      float y = 0.118f + 0.062f * float(i);
      wing(mesh, 14, 0.09f, 0.05f, kCarbon, kCarbon, [&](float v, V3& lead, float& chord, float& pitch) {
        lead = {side * mixf(0.690f, 0.735f + 0.006f * i, v), y + 0.012f * v, -0.835f + 0.028f * i + 0.05f * v};
        chord = mixf(0.330f, 0.250f, v) - 0.022f * float(i);
        pitch = 0.16f;
      });
    }
    panel(mesh, 18, 10, 0.008f, kCarbon, [&](float u, float v) {
      float z = mixf(-0.900f, -0.420f, v);
      return V3{side * mixf(0.45f, 0.742f, u), 0.058f + 0.010f * std::sin(u * kPi), z};
    });
    panel(mesh, 8, 60, 0.006f, kCarbon, [&](float u, float v) {
      float z = mixf(-0.12f, 0.98f, u);
      float wave = 0.010f * smooth(0.35f, 0.65f, std::fabs(std::fmod(u * 5.0f, 1.0f) - 0.5f) * 2.0f);
      return V3{side * (floor_half_width(z) - 0.010f + 0.012f * v), mixf(0.072f, 0.116f + wave, v), z};
    });
    for (int i = 0; i < 3; i++) {
      panel(mesh, 8, 14, 0.005f, kCarbon, [&](float u, float v) {
        float z = mixf(0.86f + 0.07f * i, 1.10f + 0.03f * i, u);
        return V3{side * (0.700f - 0.052f * i - 0.040f * u), mixf(0.070f, 0.125f + 0.030f * u, v), z};
      });
    }
    V3 stay[2] = {{side * 0.700f, 0.092f, 0.62f}, {side * 0.560f, 0.300f, 0.56f}};
    tube(mesh, stay, 2, 0.0045f, 0.0045f, {0, 0, 1}, kMetal, 1, 10);
  }
}

struct WingLine {
  V3 lead;
  float chord, pitch;
};

WingLine front_wing_line(int element, float t) {
  float sweep = 0.150f * t * t;
  float hump = std::sin(clampf(t * 1.06f, 0, 1) * kPi);
  float spoon = 1.0f - smooth(0.05f, 0.34f, t);
  float outer = smooth(0.70f, 1.0f, t);
  WingLine line;
  if (element == 0) {
    line.lead = {0, 0.074f + 0.036f * spoon + 0.014f * hump + 0.018f * outer, -2.880f + sweep};
    line.chord = 0.235f - 0.030f * outer;
    line.pitch = 0.055f + 0.05f * hump;
  } else if (element == 1) {
    line.lead = {0, 0.108f + 0.030f * spoon + 0.030f * hump + 0.010f * outer, -2.668f + sweep * 0.82f};
    line.chord = 0.165f - 0.018f * outer - 0.030f * spoon;
    line.pitch = 0.270f + 0.10f * hump - 0.08f * outer;
  } else {
    line.lead = {0, 0.158f + 0.026f * spoon + 0.052f * hump - 0.004f * outer, -2.535f + sweep * 0.66f};
    line.chord = 0.150f - 0.020f * outer - 0.045f * spoon;
    line.pitch = 0.440f + 0.13f * hump - 0.16f * outer;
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
  constexpr float kSpan = 0.892f;
  wing(mesh, 120, 0.105f, 0.060f, kPaint, kCarbon, [&](float v, V3& lead, float& chord, float& pitch) {
    float x = mixf(-kSpan, kSpan, v);
    WingLine line = front_wing_line(0, std::fabs(x) / kSpan);
    lead = line.lead + V3{x, 0, 0};
    chord = line.chord;
    pitch = line.pitch;
  });
  for (float side : {-1.0f, 1.0f}) {
    for (int element = 1; element < 3; element++) {
      wing(mesh, 80, 0.080f, 0.062f, kPaint, kCarbon, [&](float v, V3& lead, float& chord, float& pitch) {
        float x = mixf(element == 1 ? 0.092f : 0.110f, kSpan, v);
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
        float z = mixf(-2.752f, -2.700f, v) + 0.012f * std::sin(v * kPi) + 0.135f * g_shape.second_mount;
        return V3{side * (mixf(0.074f, 0.066f, v) + 0.0065f * std::sin(a) * (1.0f + 0.8f * std::pow(std::fabs(v - 0.5f) * 2, 6.0f))),
                  mixf(0.112f + 0.034f * g_shape.second_mount, 0.240f + g_shape.nose_lift, v), z + chord * std::cos(a)};
      };
      grid(mesh, 24, 32, position, [](V3, float, float) { return uint32_t(kCarbon); });
    }
    for (float x : {0.300f, 0.560f}) {
      WingLine middle = front_wing_line(1, x / kSpan), high = front_wing_line(2, x / kSpan);
      V3 a = middle.lead + V3{side * x, 0.022f, 0.050f}, b = high.lead + V3{side * x, 0.050f, 0.075f};
      pebble(mesh, mix(a, b, 0.5f), {0.011f, 0.017f, 0.105f}, 2.2f, 18, kCarbon);
    }
    panel(mesh, 30, 44, 0.009f, kPaint, [&](float u, float v) {
      float front = -2.765f + 0.075f * std::pow(v, 1.6f), back = -2.292f - 0.030f * (1.0f - v) + 0.01f * v;
      float z = mixf(front, back, u);
      float top = mixf(0.150f, 0.318f, smooth(0.02f, 0.62f, u)) - 0.030f * std::pow(clampf((u - 0.86f) / 0.14f, 0, 1), 2.0f);
      float y = mixf(0.048f, top, v);
      float curl = 0.034f * std::sin(v * kPi * 0.9f) * (0.35f + 0.65f * u) + 0.040f * u * u * (1.0f - 0.45f * v);
      return V3{side * (kSpan - 0.004f + curl), y, z};
    });
    panel(mesh, 14, 36, 0.008f, kCarbon, [&](float u, float v) {
      float z = mixf(-2.750f, -2.300f, u);
      float lift = 0.026f * v * v * smooth(0.10f, 0.55f, u);
      return V3{side * mixf(kSpan - 0.030f, 0.950f, v * std::sqrt(smooth(-0.05f, 0.22f, u))), 0.047f + lift, z};
    });
    wing(mesh, 18, 0.07f, 0.09f, kPaint, kCarbon, [&](float v, V3& lead, float& chord, float& pitch) {
      lead = {side * mixf(0.915f, 0.950f, v), 0.148f + 0.020f * v, mixf(-2.625f, -2.545f, v)};
      chord = mixf(0.240f, 0.150f, v);
      pitch = 0.30f;
    });
    pebble(mesh, {side * 0.172f, 0.352f, -2.480f}, {0.017f, 0.017f, 0.044f}, 2.6f, 16, kCarbon);
    arm(mesh, {side * 0.170f, 0.350f, -2.480f}, {side * 0.118f, 0.340f, -2.470f}, 0.034f, 0.008f, 0.0f, kCarbon);
    bolt(mesh, {side * 0.172f, 0.352f, -2.524f}, {0, 0, 1}, 0.010f, 0.002f, kLens);
  }
}

void build_rear_wing(Mesh& mesh) {
  constexpr float kHalf = 0.512f;
  struct Element {
    float y, z, chord, pitch, thickness, camber;
    uint32_t top, bottom;
  };
  const Element elements[] = {{0.762f, 1.835f, 0.262f, 0.150f, 0.105f, 0.085f, kPaint, kCarbon},
                              {0.812f, 2.075f, 0.165f, 0.400f, 0.085f, 0.075f, kPaint, kPaint},
                              {0.878f, 2.205f, 0.128f, 0.620f, 0.080f, 0.065f, kPaint, kPaint}};
  for (const Element& e : elements) {
    wing(mesh, 88, e.thickness, e.camber, e.top, e.bottom, [&](float v, V3& lead, float& chord, float& pitch) {
      float t = v * 2 - 1, tip = smooth(0.70f, 1.0f, std::fabs(t));
      lead = {t * kHalf, e.y + 0.016f * std::cos(t * kPi) - 0.010f * tip, e.z + 0.014f * tip};
      chord = e.chord - 0.012f * tip;
      pitch = e.pitch * (1.0f - 0.12f * tip);
    });
  }
  for (float side : {-1.0f, 1.0f}) {
    panel(mesh, 44, 44, 0.011f, kPaint, [&](float u, float v) {
      float front = mixf(1.880f, 1.800f, smooth(0.0f, 0.55f, v));
      float back = mixf(2.150f, 2.338f, smooth(0.10f, 0.50f, v));
      float corner = 0.050f * std::pow(clampf((v - 0.88f) / 0.12f, 0, 1), 2.0f);
      float z = mixf(front + corner * 1.4f, back - corner * 0.5f, u);
      float x = mixf(0.478f, kHalf + 0.004f, smooth(0.0f, 0.45f, v));
      return V3{side * x, mixf(0.520f, 0.938f, v), z};
    });
    for (int i = 0; i < 3; i++) {
      panel(mesh, 2, 12, 0.004f, kDark, [&](float u, float v) {
        float y = 0.836f + 0.022f * float(i);
        return V3{side * (kHalf + 0.0105f), y + 0.006f * v, mixf(1.850f, 1.990f, u)};
      });
    }
    block(mesh, {side * (kHalf + 0.004f), 0.700f, 2.338f}, {0.006f, 0.095f, 0.004f}, 0.0f, kRainLight);
    float apart = g_shape.single_pylon > 0.5f ? 0.0f : side * 0.082f;
    if (side > 0 || apart != 0.0f) {
      V3 pylon[6] = {{apart, 0.420f, 1.840f}, {apart, 0.560f, 1.792f}, {apart, 0.700f, 1.766f},
                     {apart, 0.800f, 1.790f}, {apart, 0.822f, 1.848f}, {apart, 0.772f, 1.892f}};
      tube(mesh, pylon, 6, 0.030f, 0.0055f, {0, 0, 1}, kCarbon, 60, 20);
    }
  }
  pebble(mesh, {0, 0.905f, 2.115f}, {0.020f, 0.022f, 0.115f}, 2.3f, 20, kCarbon);
  V3 rod[2] = {{0, 0.895f, 2.200f}, {0, 0.915f, 2.270f}};
  tube(mesh, rod, 2, 0.007f, 0.007f, {1, 0, 0}, kMetal, 1, 12);
  pipe(mesh, {0, 0.445f, 1.740f}, {0, 0.462f, 2.020f}, 0.054f, 0.050f);
  for (float side : {-1.0f, 1.0f}) {
    pipe(mesh, {side * 0.072f, 0.424f, 1.780f}, {side * 0.070f, 0.436f, 1.965f}, 0.017f, 0.0145f);
  }
  pebble(mesh, {0, 0.312f, 2.212f}, {0.046f, 0.070f, 0.036f}, 7.0f, 30, kDark);
  panel(mesh, 1, 1, 0.003f, kRainLight, [](float u, float v) {
    return V3{(u - 0.5f) * 0.066f, mixf(0.258f, 0.366f, v), 2.2495f};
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
  panel(mesh, 14, 72, 0.011f, kPaint, [](float u, float v) {
    float z = mixf(g_shape.fin_start, 1.960f, u);
    V3 base = drop_onto(body_field, {0, 1.05f, std::fmin(z, 1.842f)}, {0, -1, 0}, 0.8f);
    float low = base.y - 0.020f;
    float high = 0.62f + (mixf(0.285f, 0.242f, smooth(0.0f, 1.0f, u)) - 0.085f * g_shape.fin_step * smooth(0.60f, 0.66f, u)) * g_shape.fin_height - 0.42f * std::pow(clampf((u - 0.90f) / 0.10f, 0, 1), 2.2f);
    float rise = smooth(0.0f, 0.30f, u);
    return V3{0.0f, mixf(low, std::fmax(mixf(low + 0.02f, high, rise), low + 0.004f), v), z};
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
          float ends = std::sin(clampf(u, 0, 1) * kPi);
          float zz = z + shift + (v - 0.5f) * (material == kDark ? 0.030f : 0.034f) + 0.030f * (u - 0.5f);
          V3 hit = drop_onto(body_field, {side * x, 0.90f, zz}, {0, -1, 0}, 0.7f);
          V3 n = normalize(field_normal(body_field, hit, 0.004f));
          return hit + n * (0.0014f + mixf(lift_front, lift_back, v) * std::sqrt(ends));
        });
      };
      strip(0.0004f, 0.0120f, -0.016f, kPaint);
      strip(0.0005f, 0.0005f, 0.011f, kDark);
    }
    pebble(mesh, {side * 0.560f, 0.745f, -0.640f}, {0.098f, 0.034f, 0.036f}, 3.2f, 34, kPaint);
    block(mesh, {side * 0.560f, 0.745f, -0.602f}, {0.084f, 0.024f, 0.003f}, 0.03f, kMirror);
    auto stay = [&](V3 from, V3 aim, float chord, float thickness) {
      V3 toward = normalize(aim - from);
      arm(mesh, from, drop_onto(body_field, from, toward, 0.9f) + toward * 0.010f, chord, thickness, 0.3f, kCarbon);
    };
    stay({side * 0.520f, 0.722f, -0.632f}, {side * 0.260f, 0.560f, -0.560f}, 0.046f, 0.008f);
    stay({side * 0.590f, 0.716f, -0.620f}, {side * 0.520f, 0.530f, -0.240f}, 0.034f, 0.007f);
    V3 mast[2] = {{side * 0.050f, 0.630f, -1.200f}, {side * 0.050f, 0.682f, -1.188f}};
    tube(mesh, mast, 2, 0.008f, 0.0018f, {0, 0, 1}, kDark, 1, 12);
  }
  strut(mesh, {0, 0.615f, -1.330f}, {0, 0.692f, -1.340f}, 0.007f, 0.003f, kCarbon);
  V3 pitot[2] = {{0, 0.692f, -1.330f}, {0, 0.692f, -1.410f}};
  tube(mesh, pitot, 2, 0.0032f, 0.0032f, {1, 0, 0}, kMetal, 1, 12);
  arm(mesh, {0, 1.018f, 0.200f}, {0, 0.955f, 0.215f}, 0.080f, 0.020f, 0.3f, kCarbon);
  pebble(mesh, {0, 1.030f, 0.195f}, {0.086f, 0.019f, 0.046f}, 3.0f, 30, kAccent);
  for (float x : {-0.052f, 0.052f}) bolt(mesh, {x, 1.030f, 0.151f}, {0, 0, 1}, 0.011f, 0.003f, kLens);
  for (int i = 0; i < 3; i++) {
    V3 whisker[2] = {{0.030f * float(i - 1), 0.960f, 0.330f + 0.02f * i}, {0.030f * float(i - 1), 1.030f, 0.340f + 0.02f * i}};
    tube(mesh, whisker, 2, 0.0022f, 0.0022f, {1, 0, 0}, kDark, 1, 8);
  }
  panel(mesh, 1, 1, 0.002f, kScreen, [](float u, float v) {
    float y = mixf(0.572f, 0.622f, v);
    return V3{(u - 0.5f) * 0.108f, y, -0.5585f - (y - 0.575f) * 0.35f};
  });
  for (int i = 0; i < 16; i++) {
    float column = float(i % 4) - 1.5f;
    float x = i < 8 ? (column < 0 ? -0.078f : 0.078f) + std::fmod(float(i), 2.0f) * 0.022f - 0.011f : column * 0.026f;
    float y = i < 8 ? 0.612f - 0.024f * float(i / 4) : 0.552f - 0.024f * float((i - 8) / 4);
    float zz = -0.5560f - (y - 0.575f) * 0.35f;
    bolt(mesh, {x, y, zz}, normalize(V3{0, 0.33f, 1}), i % 5 == 0 ? 0.0085f : 0.0060f, 0.005f, i % 5 == 0 ? kMetal : kButton);
  }
  for (float side : {-1.0f, 1.0f}) {
    V3 strap[5] = {{side * 0.070f, 0.602f, -0.060f}, {side * 0.076f, 0.610f, -0.150f}, {side * 0.074f, 0.570f, -0.235f},
                   {side * 0.062f, 0.480f, -0.275f}, {side * 0.040f, 0.400f, -0.290f}};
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
      radius = 0.3600f - 0.0045f * q * q * q;
    } else {
      float b = (a - 0.40f) / 0.60f;
      float turn = clampf(b / 0.36f, 0, 1) * kPi * 0.5f;
      float fall = clampf((b - 0.36f) / 0.64f, 0, 1);
      axial = h - 0.046f + 0.040f * std::sin(turn) + 0.006f * std::sin(fall * kPi) - 0.020f * fall * fall;
      radius = 0.3555f - 0.036f * (1.0f - std::cos(turn)) - (0.3195f - 0.2300f) * fall;
    }
    tyre[i] = {sign * axial, radius};
  }
  lathe(mesh, 96, 160, 60.0f, kTyre, [&](float v) { return polyline(tyre, kProfile, v); });

  float face = side * (h - 0.026f);
  const V2 rim[] = {{side * (h - 0.030f), 0.2360f}, {side * (h - 0.0220f), 0.2345f}, {side * (h - 0.0200f), 0.2300f},
                    {side * (h - 0.0215f), 0.2255f}, {side * (h - 0.0300f), 0.2225f}, {side * (h - 0.0450f), 0.2210f}};
  lathe(mesh, 20, 144, 32.0f, kRim, [&](float v) { return polyline(rim, 6, v); });
  const V2 inner[] = {{side * (h - 0.044f), 0.2205f}, {0, 0.2190f}, {-side * (h - 0.050f), 0.2210f}, {-side * (h - 0.026f), 0.2340f}};
  lathe(mesh, 9, 96, 40.0f, kRim, [&](float v) { return polyline(inner, 4, v); });

  constexpr int kSpokes = 9;
  auto spoke = [&](float reach, float lean, float half, float depth, uint32_t material) {
    for (int i = 0; i < kSpokes; i++) {
      float base = float(i) / kSpokes * kTau;
      Part part(mesh, 42.0f);
      grid(
          mesh, 22, 16,
          [&](float u, float v) {
            float r = mixf(0.046f, reach, v), turn = base + lean * smooth(0.30f, 1.0f, v);
            float flare = 1.0f + 0.9f * smooth(0.20f, 0.0f, v) + 0.7f * smooth(0.88f, 1.0f, v);
            float x = std::cos(u * kTau), y = std::sin(u * kTau);
            float across = signed_power(x, 0.55f) * half * flare, out = signed_power(y, 0.7f) * depth;
            float dish = 0.030f - 0.034f * std::sin(clampf(v * 1.02f, 0, 1) * kPi * 0.5f) + 0.030f * std::sin(v * kPi);
            V3 radial{0, std::sin(turn), std::cos(turn)}, side_way{0, std::cos(turn), -std::sin(turn)};
            return radial * r + side_way * across + V3{face - side * (dish + depth) + side * out, 0, 0};
          },
          [&](V3, float, float) { return material; });
    }
  };
  spoke(0.2225f, 0.150f, 0.0078f, 0.0120f, kSpoke);
  spoke(0.2225f, -0.150f, 0.0078f, 0.0120f, kSpoke);
  const V2 veil[] = {{face - side * 0.022f, 0.2200f}, {face - side * 0.024f, 0.0500f}};
  lathe(mesh, 24, 96, 40.0f, kBlur, [&](float v) { return polyline(veil, 2, v); });
  const V2 hub[] = {{face - side * 0.024f, 0.0520f}, {face - side * 0.010f, 0.0500f}, {face - side * 0.008f, 0.0460f},
                    {face - side * 0.012f, 0.0420f}, {face - side * 0.030f, 0.0400f}};
  lathe(mesh, 20, 72, 30.0f, kMetal, [&](float v) { return polyline(hub, 5, v); });
  {
    Part part(mesh, 25.0f);
    grid(
        mesh, 6, 96,
        [&](float u, float v) {
          const float x[7] = {-0.036f, -0.004f, 0.002f, 0.003f, 0.001f, -0.010f, -0.024f};
          const float r[7] = {0.0385f, 0.0385f, 0.0360f, 0.0300f, 0.0260f, 0.0250f, 0.0240f};
          int k = int(v * 6.0f + 0.5f);
          float a = u * kTau;
          float teeth = k >= 1 && k <= 3 ? 0.0024f * (std::fmod(u * 12.0f, 1.0f) < 0.5f ? 1.0f : -1.0f) : 0.0f;
          float rr = r[k] + teeth;
          return V3{face + side * x[k], rr * std::sin(a), rr * std::cos(a)};
        },
        [](V3, float, float) { return uint32_t(kAccent); });
  }
  V3 bore[2] = {{face - side * 0.030f, 0, 0}, {face - side * 0.022f, 0, 0}};
  tube(mesh, bore, 2, 0.024f, 0.024f, {0, 0, 1}, kDark, 1, 32);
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
  V3 q{std::fabs(p.x), p.y - 0.575f, p.z + 0.570f + (p.y - 0.575f) * 0.35f};
  float plate = box_distance(q, {0, 0, 0}, {0.112f, 0.070f, 0.013f}, 0.012f);
  float grip = capsule_distance(q, {0.128f, 0.058f, 0.002f}, {0.120f, -0.058f, 0.002f}, 0.0165f, 0.0165f);
  float top = capsule_distance(q, {0.060f, 0.074f, 0}, {0.126f, 0.062f, 0.002f}, 0.012f, 0.015f);
  float d = smooth_min(smooth_min(plate, grip, 0.020f), top, 0.014f);
  float hole = capsule_distance({q.x, q.y, 0}, {0.098f, 0.026f, 0}, {0.096f, -0.026f, 0}, 0.011f, 0.011f);
  return smooth_max(d, -hole, 0.006f);
}

float headrest_field(V3 p) {
  float a = std::fabs(p.x) / 0.140f, b = (p.z + 0.330f) / 0.330f;
  float ratio = std::pow(std::pow(a, 3.0f) + std::pow(std::fabs(b), 3.0f), 1.0f / 3.0f);
  float reach = std::sqrt(p.x * p.x + (p.z + 0.330f) * (p.z + 0.330f));
  float inner = ratio < 1e-3f ? -0.14f : std::fmax(reach * (1.0f - 1.0f / ratio), -0.14f);
  float a2 = std::fabs(p.x) / 0.212f, b2 = (p.z + 0.405f) / 0.455f;
  float ratio2 = std::pow(std::pow(a2, 2.7f) + std::pow(std::fabs(b2), 2.7f), 1.0f / 2.7f);
  float reach2 = std::sqrt(p.x * p.x + (p.z + 0.405f) * (p.z + 0.405f));
  float outer = ratio2 < 1e-3f ? -0.2f : std::fmax(reach2 * (1.0f - 1.0f / ratio2), -0.2f);
  float top = 0.655f + 0.035f * smooth(-0.35f, -0.02f, p.z);
  float d = std::fmax(outer + 0.003f, 0.480f - p.y);
  d = smooth_max(d, p.y - top, 0.024f);
  d = smooth_max(d, -inner, 0.030f);
  return smooth_max(d, -0.560f - p.z, 0.030f);
}

struct Piece {
  Field field, mask;
  V3 low, high;
  uint32_t material;
  float fineness;
};

const Piece kPieces[] = {
    {body_field, body_mask, {-0.80f, 0.030f, -2.860f}, {0.80f, 1.010f, 2.260f}, kPaint, 1.0f},
    {helmet_field, helmet_mask, {-0.14f, 0.560f, -0.380f}, {0.14f, 0.900f, 0.010f}, kHelmet, 0.45f},
    {driver_field, nullptr, {-0.30f, 0.270f, -0.640f}, {0.30f, 0.680f, 0.020f}, kSuit, 0.80f},
    {corner_field, corner_mask, {-0.76f, 0.130f, -2.140f}, {0.76f, 0.600f, -1.580f}, kCarbon, 1.0f},
    {corner_field, corner_mask, {-0.68f, 0.130f, 1.250f}, {0.68f, 0.600f, 1.820f}, kCarbon, 1.0f},
    {wheel_grip_field, nullptr, {-0.17f, 0.470f, -0.640f}, {0.17f, 0.680f, -0.510f}, kDark, 0.55f},
    {headrest_field, nullptr, {-0.23f, 0.460f, -0.600f}, {0.23f, 0.720f, 0.080f}, kFoam, 1.0f},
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
