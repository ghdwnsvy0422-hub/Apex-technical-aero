#include "../apex.h"

struct Particle {
  V3 pos;
  float size;
  V3 velocity;
  float age;
  float life;
  float alpha;
  float seed;
  float kind;
};
static_assert(sizeof(Particle) == 48, "particle layout is shared with Rust");

extern "C" uint32_t apex_update_particles(Particle* particles, uint32_t count, const V3* wind, float dt) {
  uint32_t alive = 0;
  for (uint32_t i = 0; i < count; i++) {
    Particle p = particles[i];
    p.age += dt;
    if (p.age >= p.life) continue;
    bool solid = p.kind > 1.5f && p.kind < 4.5f;
    if (solid) {
      p.velocity.y -= 9.81f * dt;
      if (p.pos.y + p.velocity.y * dt < p.alpha && p.velocity.y < 0.0f) {
        p.velocity = p.velocity * (p.kind < 2.5f ? 0.80f : 0.45f);
        p.velocity.y *= -0.42f;
      }
      p.velocity = p.velocity * std::exp(-0.9f * dt);
    } else if (p.kind < 4.5f) {
      float settle = 1.0f - std::exp(-2.6f * dt);
      p.velocity = mix(p.velocity, *wind + V3{0, 0.55f, 0}, settle);
      float angle = p.seed * kTau + p.age * 2.0f;
      p.velocity = p.velocity + V3{std::cos(angle), 0.0f, std::sin(angle)} * (0.8f * dt);
      p.size += (p.kind < 0.5f ? 2.3f : 1.7f) * dt;
    }
    if (p.kind > 5.5f) {
      float settle = 1.0f - std::exp(-1.7f * dt);
      p.velocity = mix(p.velocity, *wind + V3{0, 0.25f, 0}, settle);
      p.size += 2.6f * std::exp(-0.7f * p.age) * dt;
    }
    p.pos = p.pos + p.velocity * dt;
    particles[alive++] = p;
  }
  return alive;
}
