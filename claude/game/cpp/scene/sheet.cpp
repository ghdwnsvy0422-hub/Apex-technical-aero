#include <algorithm>
#include <vector>

#include "../apex.h"

namespace {

struct Curves {
  float linear[256];
  uint8_t encoded[4097];
  Curves() {
    for (int i = 0; i < 256; i++) {
      float x = float(i) / 255.0f;
      linear[i] = x <= 0.04045f ? x / 12.92f : std::pow((x + 0.055f) / 1.055f, 2.4f);
    }
    for (int i = 0; i <= 4096; i++) {
      float x = float(i) / 4096.0f;
      float y = x <= 0.0031308f ? x * 12.92f : 1.055f * std::pow(x, 1.0f / 2.4f) - 0.055f;
      encoded[i] = uint8_t(clampf(y, 0, 1) * 255.0f + 0.5f);
    }
  }
};

void halve(const std::vector<uint8_t>& source, uint32_t w, uint32_t h, std::vector<uint8_t>& out, uint32_t nw, uint32_t nh) {
  static const Curves curves;
  out.resize(size_t(nw) * nh * 4);
  for (uint32_t y = 0; y < nh; y++) {
    for (uint32_t x = 0; x < nw; x++) {
      float total[3] = {0, 0, 0};
      uint32_t alpha = 0;
      for (uint32_t k = 0; k < 4; k++) {
        uint32_t sx = x * 2 + (k & 1), sy = y * 2 + (k >> 1);
        const uint8_t* p = &source[(size_t(sy < h ? sy : h - 1) * w + (sx < w ? sx : w - 1)) * 4];
        for (int c = 0; c < 3; c++) total[c] += curves.linear[p[c]];
        alpha += p[3];
      }
      uint8_t* p = &out[(size_t(y) * nw + x) * 4];
      for (int c = 0; c < 3; c++) p[c] = curves.encoded[int(total[c] * 1024.0f + 0.5f)];
      p[3] = uint8_t(alpha / 4);
    }
  }
}

uint16_t pack565(V3 c) {
  auto q = [](float v, float top) { return uint32_t(clampf(v, 0, 255) / 255.0f * top + 0.5f); };
  return uint16_t(q(c.x, 31) << 11 | q(c.y, 63) << 5 | q(c.z, 31));
}

V3 unpack565(uint16_t c) { return {float(c >> 11) * 255.0f / 31.0f, float(c >> 5 & 63) * 255.0f / 63.0f, float(c & 31) * 255.0f / 31.0f}; }

void encode_block(const uint8_t texels[16][4], uint8_t* out) {
  V3 colours[16];
  bool open[16];
  V3 mean{0, 0, 0};
  int solid = 0;
  for (int i = 0; i < 16; i++) {
    colours[i] = {float(texels[i][0]), float(texels[i][1]), float(texels[i][2])};
    open[i] = texels[i][3] < 128;
    if (!open[i]) mean = mean + colours[i], solid++;
  }
  if (!solid) {
    const uint8_t clear[8] = {0, 0, 0, 0, 255, 255, 255, 255};
    std::memcpy(out, clear, 8);
    return;
  }
  mean = mean * (1.0f / float(solid));
  V3 axis{1, 1, 1};
  float spread = 0;
  for (int i = 0; i < 16; i++) {
    if (open[i]) continue;
    V3 d = colours[i] - mean;
    float size = dot(d, d);
    if (size > spread) spread = size, axis = d;
  }
  axis = normalize(axis);
  for (int step = 0; step < 4 && spread > 1; step++) {
    V3 next{0, 0, 0};
    for (int i = 0; i < 16; i++) {
      if (!open[i]) next = next + (colours[i] - mean) * dot(colours[i] - mean, axis);
    }
    if (dot(next, next) > 0) axis = normalize(next);
  }
  float low = 1e9f, high = -1e9f;
  for (int i = 0; i < 16; i++) {
    if (open[i]) continue;
    float t = dot(colours[i] - mean, axis);
    low = std::fmin(low, t);
    high = std::fmax(high, t);
  }
  uint16_t a = pack565(mean + axis * high), b = pack565(mean + axis * low);
  bool holes = solid < 16;
  if ((a > b) == holes && a != b) std::swap(a, b);
  V3 table[4] = {unpack565(a), unpack565(b)};
  int entries = 3;
  if (a > b) {
    table[2] = mix(table[0], table[1], 1.0f / 3.0f);
    table[3] = mix(table[0], table[1], 2.0f / 3.0f);
    entries = 4;
  } else {
    table[2] = mix(table[0], table[1], 0.5f);
  }
  uint32_t bits = 0;
  for (int i = 0; i < 16; i++) {
    uint32_t best = 3;
    if (!open[i]) {
      float nearest = 1e9f;
      for (int k = 0; k < entries; k++) {
        V3 d = colours[i] - table[k];
        float distance = dot(d, d);
        if (distance < nearest) nearest = distance, best = uint32_t(k);
      }
    }
    bits |= best << (i * 2);
  }
  const uint8_t bytes[8] = {uint8_t(a), uint8_t(a >> 8), uint8_t(b), uint8_t(b >> 8), uint8_t(bits), uint8_t(bits >> 8), uint8_t(bits >> 16), uint8_t(bits >> 24)};
  std::memcpy(out, bytes, 8);
}

uint8_t* encode(const std::vector<uint8_t>& image, uint32_t w, uint32_t h, uint8_t* out) {
  for (uint32_t y = 0; y < h; y += 4) {
    for (uint32_t x = 0; x < w; x += 4) {
      uint8_t texels[16][4];
      for (uint32_t k = 0; k < 16; k++) {
        uint32_t sx = x + k % 4, sy = y + k / 4;
        std::memcpy(texels[k], &image[(size_t(sy < h ? sy : h - 1) * w + (sx < w ? sx : w - 1)) * 4], 4);
      }
      encode_block(texels, out);
      out += 8;
    }
  }
  return out;
}

void encode_channel(const uint8_t values[16], uint8_t* out) {
  uint8_t low = 255, high = 0;
  for (int i = 0; i < 16; i++) low = std::min(low, values[i]), high = std::max(high, values[i]);
  uint64_t bits = 0;
  if (high > low) {
    float scale = 7.0f / float(high - low);
    for (int i = 0; i < 16; i++) {
      int step = int(float(high - values[i]) * scale + 0.5f);
      uint64_t code = step == 0 ? 0 : step == 7 ? 1 : uint64_t(step) + 1;
      bits |= code << (i * 3);
    }
  }
  out[0] = high;
  out[1] = low;
  for (int i = 0; i < 6; i++) out[2 + i] = uint8_t(bits >> (i * 8));
}

template <class Write>
uint8_t* encode_wide(const std::vector<uint8_t>& image, uint32_t w, uint32_t h, uint8_t* out, Write write) {
  for (uint32_t y = 0; y < h; y += 4) {
    for (uint32_t x = 0; x < w; x += 4) {
      uint8_t texels[16][4];
      for (uint32_t k = 0; k < 16; k++) {
        uint32_t sx = std::min(x + k % 4, w - 1), sy = std::min(y + k / 4, h - 1);
        std::memcpy(texels[k], &image[(size_t(sy) * w + sx) * 4], 4);
      }
      write(texels, out);
      out += 16;
    }
  }
  return out;
}

void channel_of(const uint8_t texels[16][4], int channel, uint8_t values[16]) {
  for (int i = 0; i < 16; i++) values[i] = texels[i][channel];
}

void halve_normals(const std::vector<uint8_t>& source, uint32_t w, uint32_t h, std::vector<uint8_t>& out, uint32_t nw, uint32_t nh) {
  out.resize(size_t(nw) * nh * 4);
  for (uint32_t y = 0; y < nh; y++) {
    for (uint32_t x = 0; x < nw; x++) {
      float total[4] = {0, 0, 0, 0};
      for (uint32_t k = 0; k < 4; k++) {
        const uint8_t* p = &source[(size_t(std::min(y * 2 + (k >> 1), h - 1)) * w + std::min(x * 2 + (k & 1), w - 1)) * 4];
        for (int c = 0; c < 4; c++) total[c] += p[c];
      }
      for (int c = 0; c < 4; c++) out[(size_t(y) * nw + x) * 4 + size_t(c)] = uint8_t(total[c] * 0.25f + 0.5f);
    }
  }
}

uint64_t pair_size(uint32_t w, uint32_t h, uint32_t levels, uint32_t packed) {
  uint64_t total = 0;
  for (uint32_t i = 0; i < levels; i++) {
    uint64_t lw = std::max(w >> i, 1u), lh = std::max(h >> i, 1u);
    total += packed ? (lw + 3) / 4 * ((lh + 3) / 4) * 16 : lw * lh * 4;
  }
  return total;
}

void pack_pair(const uint8_t* colour, const uint8_t* normal, uint32_t w, uint32_t h, uint32_t levels, bool packed, bool roughen, uint8_t* colour_out, uint8_t* normal_out) {
  std::vector<uint8_t> paint(colour, colour + size_t(w) * h * 4), bumps(normal, normal + size_t(w) * h * 4), rough, next;
  for (uint32_t i = 0; i < levels; i++) {
    rough = paint;
    for (size_t k = 0; roughen && k < size_t(w) * h; k++) {
      V3 n{float(bumps[k * 4]) / 127.5f - 1, float(bumps[k * 4 + 1]) / 127.5f - 1, float(bumps[k * 4 + 2]) / 127.5f - 1};
      float lost = i ? clampf(1.0f - length(n), 0, 1) : 0.0f;
      float r = float(paint[k * 4 + 3]) / 255.0f;
      rough[k * 4 + 3] = uint8_t(clampf(std::sqrt(r * r + lost * 0.8f), 0, 1) * 255.0f + 0.5f);
    }
    if (packed) {
      colour_out = encode_wide(rough, w, h, colour_out, [](const uint8_t texels[16][4], uint8_t* out) {
        uint8_t values[16], solid[16][4];
        channel_of(texels, 3, values);
        encode_channel(values, out);
        std::memcpy(solid, texels, sizeof(solid));
        for (auto& texel : solid) texel[3] = 255;
        encode_block(solid, out + 8);
      });
      normal_out = encode_wide(bumps, w, h, normal_out, [](const uint8_t texels[16][4], uint8_t* out) {
        uint8_t values[16];
        channel_of(texels, 0, values);
        encode_channel(values, out);
        channel_of(texels, 1, values);
        encode_channel(values, out + 8);
      });
    } else {
      std::memcpy(colour_out, rough.data(), rough.size());
      std::memcpy(normal_out, bumps.data(), bumps.size());
      colour_out += rough.size();
      normal_out += bumps.size();
    }
    uint32_t nw = std::max(w / 2, 1u), nh = std::max(h / 2, 1u);
    halve(paint, w, h, next, nw, nh);
    paint.swap(next);
    halve_normals(bumps, w, h, next, nw, nh);
    bumps.swap(next);
    w = nw;
    h = nh;
  }
}

}  // namespace

extern "C" uint64_t apex_surface_size(uint32_t size, uint32_t levels, uint32_t packed) { return pair_size(size, size, levels, packed); }

extern "C" void apex_surface(const uint8_t* colour, const uint8_t* normal, uint32_t size, uint32_t levels, uint32_t packed, uint8_t* colour_out, uint8_t* normal_out) {
  pack_pair(colour, normal, size, size, levels, packed != 0, true, colour_out, normal_out);
}

extern "C" uint64_t apex_clothes_size(uint32_t w, uint32_t h, uint32_t levels, uint32_t packed) { return pair_size(w, h, levels, packed); }

extern "C" void apex_clothes(const uint8_t* colour, const uint8_t* normal, uint32_t w, uint32_t h, uint32_t levels, uint32_t packed, uint8_t* colour_out, uint8_t* normal_out) {
  pack_pair(colour, normal, w, h, levels, packed != 0, false, colour_out, normal_out);
}

extern "C" uint64_t apex_sheet_size(uint32_t w, uint32_t h, uint32_t levels, uint32_t packed) {
  uint64_t total = 0;
  for (uint32_t i = 0; i < levels; i++) {
    uint64_t lw = w >> i ? w >> i : 1, lh = h >> i ? h >> i : 1;
    total += packed ? (lw + 3) / 4 * ((lh + 3) / 4) * 8 : lw * lh * 4;
  }
  return total;
}

extern "C" void apex_sheet(const uint8_t* rgba, uint32_t w, uint32_t h, uint32_t levels, uint32_t packed, uint8_t* out) {
  std::vector<uint8_t> image(rgba, rgba + size_t(w) * h * 4), next;
  for (uint32_t i = 0; i < levels; i++) {
    if (packed) {
      out = encode(image, w, h, out);
    } else {
      std::memcpy(out, image.data(), image.size());
      out += image.size();
    }
    uint32_t nw = w > 1 ? w / 2 : 1, nh = h > 1 ? h / 2 : 1;
    halve(image, w, h, next, nw, nh);
    image.swap(next);
    w = nw;
    h = nh;
  }
}
