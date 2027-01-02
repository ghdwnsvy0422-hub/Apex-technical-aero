use crate::track::Track;
use bytemuck::{Pod, Zeroable};

pub const COLUMNS: usize = 1024;
pub const ROWS: usize = 2048;
pub const GUARD: usize = 32;
pub const HALF_SPAN: f32 = 16.0;
const INNER: usize = ROWS - 2 * GUARD;
const WANTED_STEP: f32 = 0.25;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Station {
    line: f32,
    braking: f32,
    curvature: f32,
    speed: f32,
}

extern "C" {
    #[allow(clippy::too_many_arguments)]
    fn apex_marks(stations: *const Station, count: u32, length: f32, half_width: f32, half_span: f32, grid_line: f32, columns: u32, rows: u32, first: u32, last: u32, out: *mut u8);
}

pub struct Marks {
    pub layers: usize,
    pub data: Vec<u8>,
    length: f32,
}

impl Marks {
    pub fn build(track: &Track) -> Marks {
        let stations: Vec<Station> = track
            .samples
            .iter()
            .map(|s| Station { line: s.line, braking: s.braking, curvature: s.curvature, speed: s.speed })
            .collect();
        let layers = (track.length / (INNER as f32 * WANTED_STEP)).round().max(1.0) as usize;
        let rows = layers * INNER;
        let bytes = COLUMNS * 2;
        let mut lap = vec![0u8; rows * bytes];
        let threads = crate::host::thread::available_parallelism().map_or(4, |n| n.get());
        let share = rows.div_ceil(threads);
        crate::host::thread::scope(|scope| {
            for (k, part) in lap.chunks_mut(share * bytes).enumerate() {
                let stations = &stations;
                scope.spawn(move || {
                    let first = (k * share) as u32;
                    let last = first + (part.len() / bytes) as u32;
                    unsafe {
                        apex_marks(
                            stations.as_ptr(), stations.len() as u32, track.length, track.half_width, HALF_SPAN, track.length,
                            COLUMNS as u32, rows as u32, first, last, part.as_mut_ptr(),
                        )
                    }
                });
            }
        });
        let mut data = Vec::with_capacity(layers * ROWS * bytes);
        for layer in 0..layers {
            for row in 0..ROWS {
                let at = (layer * INNER + row + rows - GUARD) % rows * bytes;
                data.extend_from_slice(&lap[at..at + bytes]);
            }
        }
        Marks { layers, data, length: track.length }
    }

    pub fn kept(layers: usize, data: Vec<u8>, track: &Track) -> Option<Marks> {
        (layers > 0 && data.len() == layers * ROWS * COLUMNS * 2).then_some(Marks { layers, data, length: track.length })
    }

    fn read(&self, s: f32, d: f32, channel: usize) -> f32 {
        let row = (s.rem_euclid(self.length) / self.length * (self.layers * INNER) as f32) as usize;
        let (layer, row) = ((row / INNER).min(self.layers - 1), row % INNER + GUARD);
        let column = ((d + HALF_SPAN) / (2.0 * HALF_SPAN) * COLUMNS as f32).clamp(0.0, COLUMNS as f32 - 1.0) as usize;
        self.data[((layer * ROWS + row) * COLUMNS + column) * 2 + channel] as f32 / 255.0
    }

    pub fn rubber(&self, s: f32, d: f32) -> f32 {
        self.read(s, d, 0)
    }

    pub fn dust(&self, s: f32, d: f32) -> f32 {
        self.read(s, d, 1)
    }
}

pub fn halved(data: &[u8], width: usize, height: usize) -> Vec<u8> {
    let (w, h) = (width / 2, height / 2);
    let mut next = Vec::with_capacity(w * h * 2);
    for y in 0..h {
        for x in 0..w {
            for c in 0..2 {
                let at = |dx: usize, dy: usize| data[((y * 2 + dy) * width + x * 2 + dx) * 2 + c] as u32;
                next.push(((at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1) + 2) / 4) as u8);
            }
        }
    }
    next
}
