use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use wgpu::*;

pub const STAGES: [&str; 7] = ["SHADOWS", "REFLECTIONS", "PANELS", "MIRRORS", "DEPTH", "SCENE", "LENS"];
pub const NEEDS: Features = Features::TIMESTAMP_QUERY.union(Features::TIMESTAMP_QUERY_INSIDE_ENCODERS);
const MARKS: u32 = STAGES.len() as u32 + 1;
const BYTES: u64 = MARKS as u64 * 8;
const SLOTS: usize = 3;
const SETTLING: f32 = 0.1;

struct Slot {
    buffer: Buffer,
    ready: Arc<AtomicBool>,
    waiting: bool,
}

pub struct Probe {
    queries: QuerySet,
    resolved: Buffer,
    slots: Vec<Slot>,
    current: Option<usize>,
    period: f32,
    marked: u32,
    costs: Option<[f32; STAGES.len()]>,
}

pub fn costs(stamps: &[u64], period: f32) -> [f32; STAGES.len()] {
    std::array::from_fn(|k| stamps[k + 1].saturating_sub(stamps[k]) as f32 * period / 1e6)
}

impl Probe {
    pub fn new(device: &Device, queue: &Queue) -> Option<Probe> {
        if !device.features().contains(NEEDS) {
            return None;
        }
        let buffer = |usage| device.create_buffer(&BufferDescriptor { label: Some("probe"), size: BYTES, usage, mapped_at_creation: false });
        Some(Probe {
            queries: device.create_query_set(&QuerySetDescriptor { label: Some("probe"), ty: QueryType::Timestamp, count: MARKS }),
            resolved: buffer(BufferUsages::QUERY_RESOLVE | BufferUsages::COPY_SRC),
            slots: (0..SLOTS).map(|_| Slot { buffer: buffer(BufferUsages::MAP_READ | BufferUsages::COPY_DST), ready: Arc::default(), waiting: false }).collect(),
            current: None,
            period: queue.get_timestamp_period(),
            marked: 0,
            costs: None,
        })
    }

    pub fn costs(&self) -> Option<&[f32; STAGES.len()]> {
        self.costs.as_ref()
    }

    pub fn begin(&mut self, encoder: &mut CommandEncoder) {
        for slot in self.slots.iter_mut().filter(|slot| slot.waiting && slot.ready.swap(false, Ordering::Acquire)) {
            let stamps: Vec<u64> = bytemuck::cast_slice(&slot.buffer.slice(..).get_mapped_range()).to_vec();
            slot.buffer.unmap();
            slot.waiting = false;
            let fresh = costs(&stamps, self.period);
            let known = self.costs.get_or_insert(fresh);
            known.iter_mut().zip(fresh).for_each(|(known, fresh)| *known += (fresh - *known) * SETTLING);
        }
        self.marked = 0;
        self.current = self.slots.iter().position(|slot| !slot.waiting);
        self.mark(encoder);
    }

    pub fn mark(&mut self, encoder: &mut CommandEncoder) {
        if self.current.is_some() {
            encoder.write_timestamp(&self.queries, self.marked);
            self.marked += 1;
        }
    }

    pub fn end(&mut self, encoder: &mut CommandEncoder) {
        let Some(slot) = self.current else { return };
        encoder.resolve_query_set(&self.queries, 0..MARKS, &self.resolved, 0);
        encoder.copy_buffer_to_buffer(&self.resolved, 0, &self.slots[slot].buffer, 0, BYTES);
    }

    pub fn collect(&mut self) {
        let Some(at) = self.current.take() else { return };
        let slot = &mut self.slots[at];
        let ready = slot.ready.clone();
        slot.waiting = true;
        slot.buffer.slice(..).map_async(MapMode::Read, move |result| ready.store(result.is_ok(), Ordering::Release));
    }
}
