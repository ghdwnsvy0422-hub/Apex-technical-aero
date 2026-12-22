#pragma once

struct Shape {
  float nose_width, nose_short, nose_lift, nose_square;
  float inlet_width, inlet_height, inlet_square, inlet_rise, lip, sweep;
  float pod_width, pod_drop, pod_tail, undercut, undercut_end, slide;
  float airbox_width, airbox_height, airbox_point, horns;
  float spine_width, fin_height, fin_start, fin_step;
  float pullrod, anti_dive, single_pylon, second_mount;
};

extern Shape g_shape;
