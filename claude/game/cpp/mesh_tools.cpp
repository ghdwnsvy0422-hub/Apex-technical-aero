#include "apex.h"

namespace {

struct Corner {
  int32_t cell[3];
  uint32_t vertex;
};

int compare_corners(const void* a, const void* b) {
  const Corner* p = static_cast<const Corner*>(a);
  const Corner* q = static_cast<const Corner*>(b);
  for (int i = 0; i < 3; i++) {
    if (p->cell[i] != q->cell[i]) return p->cell[i] < q->cell[i] ? -1 : 1;
  }
  return p->vertex < q->vertex ? -1 : (p->vertex > q->vertex ? 1 : 0);
}

bool same_cell(const Corner& a, const Corner& b) {
  return a.cell[0] == b.cell[0] && a.cell[1] == b.cell[1] && a.cell[2] == b.cell[2];
}

constexpr int kCacheSize = 24;

float vertex_score(int cache_position, uint32_t remaining) {
  if (remaining == 0) return -1.0f;
  float score = 0.0f;
  if (cache_position >= 0) {
    if (cache_position < 3) {
      score = 0.75f;
    } else {
      float t = 1.0f - float(cache_position - 3) / float(kCacheSize - 3);
      score = t * std::sqrt(t);
    }
  }
  return score + 2.0f / std::sqrt(float(remaining));
}

}

void smooth_normals(Mesh& mesh, uint32_t first_vertex, uint32_t first_index, float crease_degrees) {
  uint32_t count = mesh.vertex_count - first_vertex;
  if (count == 0) return;
  V3* raw = static_cast<V3*>(std::calloc(count, sizeof(V3)));
  Corner* corners = static_cast<Corner*>(std::malloc(count * sizeof(Corner)));
  for (uint32_t i = first_index; i < mesh.index_count; i += 3) {
    uint32_t a = mesh.indices[i], b = mesh.indices[i + 1], c = mesh.indices[i + 2];
    V3 pa = mesh.vertices[a].pos, pb = mesh.vertices[b].pos, pc = mesh.vertices[c].pos;
    V3 face = cross(pb - pa, pc - pa);
    for (uint32_t v : {a, b, c}) raw[v - first_vertex] = raw[v - first_vertex] + face;
  }
  for (uint32_t i = 0; i < count; i++) {
    V3 p = mesh.vertices[first_vertex + i].pos;
    corners[i] = {{int32_t(std::lround(p.x * 20000.0f)), int32_t(std::lround(p.y * 20000.0f)),
                   int32_t(std::lround(p.z * 20000.0f))},
                  i};
  }
  std::qsort(corners, count, sizeof(Corner), compare_corners);
  float limit = std::cos(crease_degrees * kPi / 180.0f);
  for (uint32_t start = 0; start < count;) {
    uint32_t end = start + 1;
    while (end < count && same_cell(corners[start], corners[end])) end++;
    for (uint32_t i = start; i < end; i++) {
      V3 own = normalize(raw[corners[i].vertex]);
      V3 total{0, 0, 0};
      for (uint32_t j = start; j < end; j++) {
        V3 other = raw[corners[j].vertex];
        if (dot(own, normalize(other)) >= limit) total = total + other;
      }
      mesh.vertices[first_vertex + corners[i].vertex].normal = normalize(total);
    }
    start = end;
  }
  std::free(raw);
  std::free(corners);
}

extern "C" void apex_optimize_vertex_cache(uint32_t* indices, uint32_t index_count, uint32_t vertex_count) {
  uint32_t triangles = index_count / 3;
  if (triangles < 2) return;
  uint32_t* offsets = static_cast<uint32_t*>(std::calloc(vertex_count + 1, sizeof(uint32_t)));
  uint32_t* remaining = static_cast<uint32_t*>(std::calloc(vertex_count, sizeof(uint32_t)));
  uint32_t* adjacency = static_cast<uint32_t*>(std::malloc(index_count * sizeof(uint32_t)));
  int* position = static_cast<int*>(std::malloc(vertex_count * sizeof(int)));
  float* score = static_cast<float*>(std::malloc(vertex_count * sizeof(float)));
  uint8_t* emitted = static_cast<uint8_t*>(std::calloc(triangles, 1));
  uint32_t* output = static_cast<uint32_t*>(std::malloc(index_count * sizeof(uint32_t)));

  for (uint32_t i = 0; i < index_count; i++) remaining[indices[i]]++;
  for (uint32_t v = 0; v < vertex_count; v++) offsets[v + 1] = offsets[v] + remaining[v];
  uint32_t* cursor = static_cast<uint32_t*>(std::malloc(vertex_count * sizeof(uint32_t)));
  std::memcpy(cursor, offsets, vertex_count * sizeof(uint32_t));
  for (uint32_t i = 0; i < index_count; i++) adjacency[cursor[indices[i]]++] = i / 3;
  std::free(cursor);
  for (uint32_t v = 0; v < vertex_count; v++) {
    position[v] = -1;
    score[v] = vertex_score(-1, remaining[v]);
  }

  uint32_t cache[kCacheSize + 3];
  int cached = 0;
  uint32_t scan = 0;
  for (uint32_t written = 0; written < triangles; written++) {
    int64_t best = -1;
    float best_score = -1.0f;
    for (int c = 0; c < cached; c++) {
      uint32_t v = cache[c];
      for (uint32_t k = offsets[v]; k < offsets[v + 1]; k++) {
        uint32_t t = adjacency[k];
        if (emitted[t]) continue;
        float s = score[indices[t * 3]] + score[indices[t * 3 + 1]] + score[indices[t * 3 + 2]];
        if (s > best_score) {
          best_score = s;
          best = t;
        }
      }
    }
    if (best < 0) {
      while (emitted[scan]) scan++;
      best = scan;
    }
    emitted[best] = 1;
    uint32_t next[kCacheSize + 3];
    int filled = 0;
    for (int k = 0; k < 3; k++) {
      uint32_t v = indices[best * 3 + k];
      output[written * 3 + k] = v;
      remaining[v]--;
      bool present = false;
      for (int j = 0; j < filled; j++) present |= next[j] == v;
      if (!present) next[filled++] = v;
    }
    int fresh = filled;
    for (int c = 0; c < cached; c++) {
      bool present = false;
      for (int j = 0; j < fresh; j++) present |= next[j] == cache[c];
      if (!present) next[filled++] = cache[c];
    }
    for (int c = 0; c < filled; c++) {
      position[next[c]] = c < kCacheSize ? c : -1;
      score[next[c]] = vertex_score(position[next[c]], remaining[next[c]]);
    }
    cached = filled < kCacheSize ? filled : kCacheSize;
    std::memcpy(cache, next, cached * sizeof(uint32_t));
  }
  std::memcpy(indices, output, index_count * sizeof(uint32_t));
  std::free(offsets);
  std::free(remaining);
  std::free(adjacency);
  std::free(position);
  std::free(score);
  std::free(emitted);
  std::free(output);
}

extern "C" void apex_dent(Vertex* vertices, uint32_t count, const V3* point, const V3* push, float radius) {
  for (uint32_t i = 0; i < count; i++) {
    float distance = length(vertices[i].pos - *point);
    if (distance >= radius) continue;
    float t = 1.0f - distance / radius;
    vertices[i].pos = vertices[i].pos + *push * (t * t);
  }
}
