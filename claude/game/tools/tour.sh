#!/bin/sh
cd "$(dirname "$0")/.."
name=$1; shift
timeout 115 target/debug/apex --tour=shots/$name.tour --no-hud --size=1280x720 "$@" > shots/$name.log 2>&1 || tail -20 shots/$name.log
rm -f shots/ck/m.jpg; montage $(sed 's/.*--shot=\([^ ]*\).*/\1/' shots/$name.tour) -tile 2x -geometry 960x540+4+4 shots/ck/m.jpg
tail -1 shots/$name.log
