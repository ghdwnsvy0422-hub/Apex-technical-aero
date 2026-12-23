#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."

tools=(g++ pkg-config libasound2-dev libudev-dev libvulkan1 mesa-vulkan-drivers xvfb xdotool openbox imagemagick 7zip g++-mingw-w64-x86-64 python3-pip)
missing=()
for tool in "${tools[@]}"; do
  dpkg-query -W -f '${Status}' "$tool" 2>/dev/null | grep -q "ok installed" || missing+=("$tool")
done
if [ ${#missing[@]} -gt 0 ]; then
  echo "== installing ${missing[*]}"
  root=$([ "$(id -u)" = 0 ] || echo sudo)
  $root apt-get update -qq
  $root env DEBIAN_FRONTEND=noninteractive apt-get install -y -qq "${missing[@]}"
fi
python3 -c "import numpy, PIL, scipy, fontTools, resvg_py" 2>/dev/null || python3 -m pip install -q numpy pillow scipy fonttools resvg_py || python3 -m pip install -q --break-system-packages numpy pillow scipy fonttools resvg_py
command -v cargo >/dev/null || { echo "Rust가 없습니다. https://rustup.rs 에서 먼저 설치하세요."; exit 1; }
if command -v rustup >/dev/null; then rustup target add x86_64-pc-windows-gnu; fi

echo "== fetching pictures"
python3 fetch_assets.py
echo "== painting cars"
python3 tools/livery.py
python3 tools/logos.py
echo "== building"
cargo build --bin apex
[ "${1:-}" = "--quick" ] && exit 0
echo "== testing"
cargo test
echo "== looking"
python3 tools/check_pictures.py
echo "== ready: cargo run"
