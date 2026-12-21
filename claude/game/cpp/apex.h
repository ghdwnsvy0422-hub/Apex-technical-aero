#pragma once
#include <cmath>
#include <cstddef>
#include <cstdint>
#include <cstdlib>
#include <cstring>
#include <initializer_list>

constexpr float kPi = 3.14159265358979f;
constexpr float kTau = 6.28318530717959f;

struct V2 {
  float x, y;
};

struct V3 {
  float x, y, z;
};

inline V3 operator+(V3 a, V3 b) { return {a.x + b.x, a.y + b.y, a.z + b.z}; }
inline V3 operator-(V3 a, V3 b) { return {a.x - b.x, a.y - b.y, a.z - b.z}; }
inline V3 operator*(V3 a, float s) { return {a.x * s, a.y * s, a.z * s}; }
inline float dot(V3 a, V3 b) { return a.x * b.x + a.y * b.y + a.z * b.z; }
inline V3 cross(V3 a, V3 b) {
  return {a.y * b.z - a.z * b.y, a.z * b.x - a.x * b.z, a.x * b.y - a.y * b.x};
}
inline float length(V3 a) { return std::sqrt(dot(a, a)); }
inline V3 normalize(V3 a) {
  float l = length(a);
  return l > 1e-12f ? a * (1.0f / l) : V3{0, 1, 0};
}
inline float mixf(float a, float b, float t) { return a + (b - a) * t; }
inline V3 mix(V3 a, V3 b, float t) { return a + (b - a) * t; }
inline float clampf(float x, float a, float b) { return x < a ? a : (x > b ? b : x); }
inline float smooth(float a, float b, float x) {
  float t = clampf((x - a) / (b - a), 0.0f, 1.0f);
  return t * t * (3.0f - 2.0f * t);
}

struct Vertex {
  V3 pos;
  V3 normal;
  V2 uv;
  uint32_t material;
};
static_assert(sizeof(Vertex) == 36, "vertex layout is shared with Rust");

struct Mesh {
  Vertex* vertices = nullptr;
  uint32_t* indices = nullptr;
  uint32_t vertex_count = 0;
  uint32_t index_count = 0;
  uint32_t vertex_capacity = 0;
  uint32_t index_capacity = 0;

  uint32_t add(const Vertex& v) {
    if (vertex_count == vertex_capacity) {
      vertex_capacity = vertex_capacity ? vertex_capacity * 2 : 4096;
      vertices = static_cast<Vertex*>(std::realloc(vertices, vertex_capacity * sizeof(Vertex)));
    }
    vertices[vertex_count] = v;
    return vertex_count++;
  }

  void triangle(uint32_t a, uint32_t b, uint32_t c) {
    if (index_count + 3 > index_capacity) {
      index_capacity = index_capacity ? index_capacity * 2 : 8192;
      indices = static_cast<uint32_t*>(std::realloc(indices, index_capacity * sizeof(uint32_t)));
    }
    indices[index_count++] = a;
    indices[index_count++] = b;
    indices[index_count++] = c;
  }
};

void smooth_normals(Mesh& mesh, uint32_t first_vertex, uint32_t first_index, float crease_degrees);
