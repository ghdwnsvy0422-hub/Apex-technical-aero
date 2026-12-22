#include "apex.h"

namespace {

struct Box {
  V3 low{1e30f, 1e30f, 1e30f};
  V3 high{-1e30f, -1e30f, -1e30f};

  void grow(V3 p) {
    low = {std::fmin(low.x, p.x), std::fmin(low.y, p.y), std::fmin(low.z, p.z)};
    high = {std::fmax(high.x, p.x), std::fmax(high.y, p.y), std::fmax(high.z, p.z)};
  }
};

struct Node {
  Box box;
  uint32_t first;
  uint32_t count;
};

struct Face {
  V3 a, u, v, middle;
};

struct Tree {
  Node* nodes;
  Face* faces;
  uint32_t node_count;
};

float axis_of(V3 p, int axis) { return axis == 0 ? p.x : (axis == 1 ? p.y : p.z); }

void split(Tree& tree, uint32_t index) {
  Node node = tree.nodes[index];
  if (node.count <= 4) return;
  Box centres;
  for (uint32_t i = 0; i < node.count; i++) centres.grow(tree.faces[node.first + i].middle);
  V3 size = centres.high - centres.low;
  int axis = size.x > size.y ? (size.x > size.z ? 0 : 2) : (size.y > size.z ? 1 : 2);
  float cut = axis_of(centres.low + centres.high, axis) * 0.5f;
  uint32_t left = node.first, right = node.first + node.count;
  while (left < right) {
    if (axis_of(tree.faces[left].middle, axis) < cut) {
      left++;
    } else {
      right--;
      Face swap = tree.faces[left];
      tree.faces[left] = tree.faces[right];
      tree.faces[right] = swap;
    }
  }
  uint32_t share = left - node.first;
  if (share == 0 || share == node.count) share = node.count / 2;
  uint32_t child = tree.node_count;
  tree.node_count += 2;
  Node halves[2] = {{Box{}, node.first, share}, {Box{}, node.first + share, node.count - share}};
  for (int k = 0; k < 2; k++) {
    for (uint32_t i = 0; i < halves[k].count; i++) {
      const Face& face = tree.faces[halves[k].first + i];
      halves[k].box.grow(face.a);
      halves[k].box.grow(face.a + face.u);
      halves[k].box.grow(face.a + face.v);
    }
    tree.nodes[child + k] = halves[k];
  }
  tree.nodes[index].first = child;
  tree.nodes[index].count = 0;
  split(tree, child);
  split(tree, child + 1);
}

float crosses(const Box& box, V3 origin, V3 inverse, float limit) {
  float x0 = (box.low.x - origin.x) * inverse.x, x1 = (box.high.x - origin.x) * inverse.x;
  float y0 = (box.low.y - origin.y) * inverse.y, y1 = (box.high.y - origin.y) * inverse.y;
  float z0 = (box.low.z - origin.z) * inverse.z, z1 = (box.high.z - origin.z) * inverse.z;
  float enter = std::fmax(std::fmax(std::fmin(x0, x1), std::fmin(y0, y1)), std::fmin(z0, z1));
  float leave = std::fmin(std::fmin(std::fmax(x0, x1), std::fmax(y0, y1)), std::fmax(z0, z1));
  return leave >= std::fmax(enter, 0.0f) && enter < limit ? std::fmax(enter, 0.0f) : 1e30f;
}

float strike(const Face& face, V3 origin, V3 direction) {
  V3 p = cross(direction, face.v);
  float d = dot(face.u, p);
  if (std::fabs(d) < 1e-12f) return 1e30f;
  float inverse = 1.0f / d;
  V3 s = origin - face.a;
  float u = dot(s, p) * inverse;
  if (u < 0.0f || u > 1.0f) return 1e30f;
  V3 q = cross(s, face.u);
  float v = dot(direction, q) * inverse;
  if (v < 0.0f || u + v > 1.0f) return 1e30f;
  float t = dot(face.v, q) * inverse;
  return t > 0.0f ? t : 1e30f;
}

float nearest(const Tree& tree, V3 origin, V3 direction, float limit) {
  auto safe = [](float x) { return 1.0f / (std::fabs(x) < 1e-8f ? 1e-8f : x); };
  V3 inverse{safe(direction.x), safe(direction.y), safe(direction.z)};
  uint32_t stack[64];
  float entry[64];
  int depth = 1;
  stack[0] = 0;
  entry[0] = 0.0f;
  while (depth > 0) {
    depth--;
    if (entry[depth] >= limit) continue;
    const Node& node = tree.nodes[stack[depth]];
    if (node.count == 0) {
      float a = crosses(tree.nodes[node.first].box, origin, inverse, limit);
      float b = crosses(tree.nodes[node.first + 1].box, origin, inverse, limit);
      uint32_t near = a <= b ? 0 : 1;
      float t[2] = {a, b};
      for (uint32_t k : {1u - near, near}) {
        if (t[k] >= limit || depth >= 64) continue;
        stack[depth] = node.first + k;
        entry[depth++] = t[k];
      }
      continue;
    }
    for (uint32_t i = 0; i < node.count; i++) {
      limit = std::fmin(limit, strike(tree.faces[node.first + i], origin, direction));
    }
  }
  return limit;
}

constexpr uint32_t kVeil = 14, kDiscCover = 15;
constexpr int kRays = 32;
constexpr float kReach = 0.9f;

float blocked(const Tree& tree, V3 p, V3 n, bool grounded) {
  V3 side = normalize(cross(std::fabs(n.y) > 0.9f ? V3{1, 0, 0} : V3{0, 1, 0}, n));
  V3 up = cross(n, side);
  V3 origin = p + n * 0.004f;
  float total = 0.0f;
  for (int i = 0; i < kRays; i++) {
    float share = (float(i) + 0.5f) / float(kRays);
    float angle = float(i) * 2.399963f;
    float r = std::sqrt(share);
    V3 direction = side * (r * std::cos(angle)) + up * (r * std::sin(angle)) + n * std::sqrt(1.0f - share);
    float hit = nearest(tree, origin, direction, kReach);
    float shade = hit < kReach ? 1.0f - (hit / kReach) * (hit / kReach) * 0.6f : 0.0f;
    if (grounded && direction.y < -0.02f) {
      float t = -origin.y / direction.y;
      V3 ground = origin + direction * t;
      float inside = (1.0f - smooth(0.55f, 1.25f, std::fabs(ground.x))) * (1.0f - smooth(2.2f, 3.1f, std::fabs(ground.z)));
      shade = std::fmax(shade, inside * 0.92f);
    }
    total += shade;
  }
  return total / float(kRays);
}

uint32_t to_byte(float x) { return uint32_t(clampf(x, 0.0f, 1.0f) * 255.0f + 0.5f); }

}

extern "C" Tree* apex_occlusion_tree(const Vertex* vertices, const uint32_t* indices, uint32_t index_count) {
  uint32_t count = index_count / 3;
  Tree* tree = static_cast<Tree*>(std::malloc(sizeof(Tree)));
  uint32_t solid = 0;
  tree->nodes = static_cast<Node*>(std::malloc(sizeof(Node) * (count * 2 + 2)));
  tree->faces = static_cast<Face*>(std::malloc(sizeof(Face) * (count + 1)));
  tree->node_count = 1;
  Node root{Box{}, 0, 0};
  for (uint32_t i = 0; i < count; i++) {
    uint32_t kind = vertices[indices[i * 3]].material & 255u;
    if (kind == kVeil || kind == kDiscCover) continue;
    V3 a = vertices[indices[i * 3]].pos, b = vertices[indices[i * 3 + 1]].pos, c = vertices[indices[i * 3 + 2]].pos;
    tree->faces[solid++] = {a, b - a, c - a, (a + b + c) * (1.0f / 3.0f)};
    root.box.grow(a);
    root.box.grow(b);
    root.box.grow(c);
  }
  root.count = solid;
  tree->nodes[0] = root;
  split(*tree, 0);
  return tree;
}

extern "C" void apex_occlusion_bake(const Tree* tree, Vertex* vertices, uint32_t count, bool grounded) {
  for (uint32_t i = 0; i < count; i++) {
    Vertex& vertex = vertices[i];
    uint32_t front = to_byte(blocked(*tree, vertex.pos, vertex.normal, grounded));
    uint32_t back = vertex.material & 255u ? to_byte(blocked(*tree, vertex.pos, vertex.normal * -1.0f, grounded)) : front;
    vertex.material = (vertex.material & 0xff0000ffu) | front << 8 | back << 16;
  }
}

extern "C" void apex_occlusion_free(Tree* tree) {
  std::free(tree->nodes);
  std::free(tree->faces);
  std::free(tree);
}
