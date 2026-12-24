#include <algorithm>
#include <vector>

#include "noise.h"

struct Station {
  float line, braking, curvature, speed;
};

namespace {

constexpr float kHalfTrack = 0.80f;
constexpr float kTyre = 0.17f;
constexpr int kCars = 70;
constexpr float kDragged = 2.2f;

struct Stamp {
  float centre, half, strength;
  int stroke = 0;
};

struct Lap {
  const Station* stations;
  int count;
  float length;
  float half_width;

  Station at(float s) const {
    float x = s / length;
    x = (x - std::floor(x)) * float(count);
    int i = int(x) % count, j = (i + 1) % count;
    float t = x - std::floor(x);
    const Station &a = stations[i], &b = stations[j];
    return {mixf(a.line, b.line, t), mixf(a.braking, b.braking, t), mixf(a.curvature, b.curvature, t), mixf(a.speed, b.speed, t)};
  }
};

struct Painter {
  const Lap& lap;
  int rows;
  float step;
  std::vector<std::vector<Stamp>> stamps;

  Painter(const Lap& l, int total) : lap(l), rows(total), step(l.length / float(total)), stamps(size_t(total)) {}

  void stamp(float s, Stamp mark) {
    int row = int(std::floor(s / step));
    stamps[size_t(((row % rows) + rows) % rows)].push_back(mark);
  }

  void drag(float s, Stamp mark) {
    float at = s / step - 0.5f;
    float part = at - std::floor(at);
    for (int k = 0; k < 2; k++) {
      Stamp share = mark;
      share.strength *= k ? part : 1.0f - part;
      stamp((std::floor(at) + float(k) + 0.5f) * step, share);
    }
  }

  void stripe(float from, float length, float centre, float drift, float half, float strength, float fade) {
    for (float t = 0; t < length; t += step) {
      float share = t / length;
      float tail = 1.0f - smooth(1.0f - fade, 1.0f, share);
      stamp(from + t, {centre + drift * share * share, half, strength * tail});
    }
  }

  void lockups(Dice& dice) {
    for (float s = 0; s < lap.length; s += 3.0f) {
      Station here = lap.at(s);
      if (here.braking < 0.45f || dice.next() > 0.16f) continue;
      float side = dice.next() > 0.5f ? kHalfTrack : -kHalfTrack;
      float centre = here.line + dice.range(-1.5f, 1.5f);
      float length = dice.range(9.0f, 46.0f);
      float strength = dice.range(0.30f, 0.85f);
      float drift = dice.range(-0.7f, 0.7f);
      stripe(s, length, centre + side, drift, dice.range(0.10f, 0.17f), strength, 0.7f);
      if (dice.next() > 0.6f) stripe(s + dice.range(0, 4), length * 0.8f, centre - side, drift, 0.13f, strength * 0.6f, 0.7f);
    }
  }

  void wide_exits(Dice& dice) {
    for (float s = 0; s < lap.length; s += 4.0f) {
      Station here = lap.at(s), next = lap.at(s + 30.0f);
      bool leaving = std::fabs(here.curvature) > 0.003f && std::fabs(next.curvature) < std::fabs(here.curvature) * 0.7f;
      if (!leaving || dice.next() > 0.30f) continue;
      float outward = here.curvature > 0 ? -1.0f : 1.0f;
      float reach = dice.range(0.5f, 4.2f);
      float length = dice.range(45.0f, 90.0f);
      float strength = dice.range(0.12f, 0.42f);
      for (float t = 0; t < length; t += step) {
        float share = t / length;
        Station now = lap.at(s + t);
        float aside = outward * reach * std::sin(share * kPi);
        float tail = smooth(0, 0.15f, share) * (1 - smooth(0.7f, 1, share));
        for (float wheel : {-kHalfTrack, kHalfTrack}) stamp(s + t, {now.line + aside + wheel, kTyre, strength * tail});
      }
    }
  }

  void spins(Dice& dice) {
    for (int k = 0; k < 11; k++) {
      float s = 0;
      for (int tries = 0; tries < 400; tries++) {
        s = dice.next() * lap.length;
        if (std::fabs(lap.at(s).curvature) > 0.004f) break;
      }
      Station here = lap.at(s);
      float outward = here.curvature > 0 ? -1.0f : 1.0f;
      float turn = dice.range(1.6f, 5.5f) * outward, distance = dice.range(28, 60);
      float reach = dice.range(3, 11);
      for (float t = 0; t < 1; t += 0.0012f) {
        float glide = 1 - (1 - t) * (1 - t);
        float yaw = turn * t * t;
        float along = s + distance * glide, across = here.line + outward * reach * glide * glide;
        float bite = smooth(0.02f, 0.2f, t) * (1 - smooth(0.85f, 1.0f, t));
        for (float x : {-kHalfTrack, kHalfTrack}) {
          for (float z : {-1.8f, 1.8f}) {
            float px = x * std::cos(yaw) - z * std::sin(yaw), pz = x * std::sin(yaw) + z * std::cos(yaw);
            float wide = 0.10f + 0.09f * std::fabs(std::sin(yaw));
            drag(along + pz, {across + px, wide, (z < 0 ? 0.34f : 0.20f) * bite, k * 4 + (x > 0) + (z > 0) * 2 + 1});
          }
        }
      }
    }
  }

  void launches(Dice& dice, float line) {
    for (int slot = 0; slot < 22; slot++) {
      float s = line - 4.0f - float(slot) * 8.0f;
      float d = slot % 2 ? 3.2f : -3.2f;
      for (int car = 0; car < 3; car++) {
        float wobble = dice.range(-0.12f, 0.12f), length = dice.range(14, 34);
        for (float wheel : {-kHalfTrack, kHalfTrack}) stripe(s, length, d + wheel + wobble, dice.range(-0.4f, 0.4f), 0.18f, dice.range(0.30f, 0.52f), 0.9f);
      }
    }
  }
};

void cover(float& ink, float amount) { ink += (1 - ink) * clampf(amount, 0, 1); }

}  // namespace

extern "C" void apex_marks(const Station* stations, uint32_t count, float length, float half_width, float half_span, float grid_line, uint32_t columns,
                           uint32_t rows, uint32_t first, uint32_t last, uint8_t* out) {
  Lap lap{stations, int(count), length, half_width};
  Painter painter(lap, int(rows));
  Dice dice{97};
  painter.lockups(dice);
  painter.wide_exits(dice);
  painter.spins(dice);
  painter.launches(dice, grid_line);
  const float cell = half_span * 2 / float(columns);
  std::vector<float> rubber(columns), dust(columns), dragged(columns);
  auto column = [&](float d) { return (d + half_span) / cell - 0.5f; };
  auto strip = [&](float s, const Stamp& mark, uint32_t seed) {
    float low = column(mark.centre - mark.half) - 1, high = column(mark.centre + mark.half) + 1;
    for (int c = std::max(0, int(std::ceil(low))); c <= std::min(int(columns) - 1, int(high)); c++) {
      float d = (float(c) + 0.5f) * cell - half_span;
      float across = (d - mark.centre) / mark.half;
      float body = clampf((1.0f - std::fabs(across)) * mark.half / cell + 0.5f, 0, 1);
      float shoulder = 0.62f + 0.38f * smooth(0.25f, 0.9f, std::fabs(across));
      float worn = 0.55f + 0.45f * field(d * 23.0f, s * 0.16f, seed);
      float amount = mark.strength * body * shoulder * worn;
      if (mark.stroke) {
        dragged[size_t(c)] = std::max(dragged[size_t(c)], amount);
      } else {
        cover(rubber[size_t(c)], amount);
      }
    }
  };
  for (uint32_t row = first; row < last; row++) {
    float s = (float(row) + 0.5f) * painter.step;
    Station here = lap.at(s);
    float corner = smooth(0.0012f, 0.006f, std::fabs(here.curvature));
    float drive = std::max(here.braking, corner * 0.8f);
    float outward = here.curvature > 0 ? -1.0f : 1.0f;
    for (uint32_t c = 0; c < columns; c++) {
      float d = (float(c) + 0.5f) * cell - half_span;
      float off = d - here.line;
      float reach = 1.9f + 0.6f * field(s * 0.013f, 1.5f, 5);
      float broad = std::exp(-off * off / (2 * reach * reach));
      float track = (std::fabs(off) - 0.80f) / 0.46f;
      float groove = 0.62f * broad + 0.38f * std::exp(-0.5f * track * track);
      float streak = 0.6f * field(d * 5.5f, s * 0.018f, 1) + 0.4f * field(d * 17.0f, s * 0.05f, 2);
      rubber[c] = groove * (0.34f + 0.42f * drive) * (0.45f + 1.0f * streak);
      float side = smooth(2.2f, 6.0f, std::fabs(off));
      float edge = smooth(half_width - 2.4f, half_width, std::fabs(d));
      float outer = d * outward > 0 ? 1.0f : 0.45f;
      float drifted = 0.55f * field(d * 0.8f, s * 0.05f, 3) + 0.45f * field(d * 4.5f, s * 0.35f, 4);
      float crumbs = smooth(0.66f, 0.80f, field(d * 9.0f, s * 1.6f, 6)) * corner * outer;
      dust[c] = clampf(side * (0.18f + 0.62f * edge) * smooth(0.18f, 0.80f, drifted) * (0.6f + 0.5f * corner * outer) + crumbs * side * 0.5f, 0, 1);
    }
    for (int car = 0; car < kCars; car++) {
      uint32_t seed = uint32_t(car) * 31 + 100;
      float spread = 0.55f + 0.75f * lattice(car, 3, 8);
      float wander = (field(s * 0.0075f, float(car) * 7.3f, seed) - 0.5f) * 2.6f * spread + (field(s * 0.031f, float(car), seed) - 0.5f) * 0.5f;
      float shown = smooth(0.42f, 0.72f, field(s * 0.011f, float(car) * 3.1f, seed + 7));
      float strength = shown * (0.065f + 0.15f * here.braking + 0.09f * corner);
      if (strength < 0.004f) continue;
      for (float wheel : {-kHalfTrack, kHalfTrack}) strip(s, {here.line + wander + wheel, kTyre + 0.03f * lattice(car, 5, 9), strength}, seed);
    }
    std::vector<Stamp>& marks = painter.stamps[row];
    std::stable_sort(marks.begin(), marks.end(), [](const Stamp& a, const Stamp& b) { return a.stroke < b.stroke; });
    for (size_t k = 0; k < marks.size(); k++) {
      strip(s, marks[k], 71);
      bool ends = k + 1 == marks.size() || marks[k + 1].stroke != marks[k].stroke;
      if (!marks[k].stroke || !ends) continue;
      for (uint32_t c = 0; c < columns; c++) {
        cover(rubber[c], dragged[c] * kDragged);
        dragged[c] = 0;
      }
    }
    for (uint32_t c = 0; c < columns; c++) {
      uint8_t* p = out + (size_t(row - first) * columns + c) * 2;
      p[0] = uint8_t(clampf(rubber[c], 0, 1) * 255 + 0.5f);
      p[1] = uint8_t(clampf(dust[c] * (1 - 0.6f * rubber[c]), 0, 1) * 255 + 0.5f);
    }
  }
}
