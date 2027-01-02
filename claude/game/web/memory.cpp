#include <cstddef>
#include <cstdlib>

void* operator new(std::size_t size) {
  if (void* made = std::malloc(size ? size : 1)) return made;
  __builtin_trap();
}
void* operator new[](std::size_t size) { return operator new(size); }
void operator delete(void* held) noexcept { std::free(held); }
void operator delete[](void* held) noexcept { std::free(held); }
void operator delete(void* held, std::size_t) noexcept { std::free(held); }
void operator delete[](void* held, std::size_t) noexcept { std::free(held); }
