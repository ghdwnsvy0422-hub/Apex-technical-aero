use super::{Player, Shared};
use std::cell::RefCell;
use std::sync::mpsc::Receiver;
use std::sync::Arc;
use wasm_bindgen::prelude::*;

const BLOCK: usize = 256;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = apexSound)]
    fn rate() -> f32;
    #[wasm_bindgen(js_namespace = apexSound)]
    fn wanted() -> usize;
    #[wasm_bindgen(js_namespace = apexSound)]
    fn push(frames: &[f32]);
}

struct Output {
    shared: Arc<Shared>,
    player: Option<Player>,
    _ended: Receiver<()>,
}

thread_local! {
    static OUTPUT: RefCell<Option<Output>> = const { RefCell::new(None) };
}

pub fn start(shared: Arc<Shared>, ended: Receiver<()>) {
    OUTPUT.with(|output| *output.borrow_mut() = Some(Output { shared, player: None, _ended: ended }));
}

pub fn pump() {
    OUTPUT.with(|output| {
        let mut output = output.borrow_mut();
        let Some(output) = output.as_mut() else { return };
        let blocks = wanted() / BLOCK;
        if blocks == 0 {
            return;
        }
        let shared = &output.shared;
        let player = output.player.get_or_insert_with(|| Player::new(rate(), shared.clone()));
        let mut frames = vec![[0.0f32; 2]; blocks * BLOCK];
        frames.chunks_mut(BLOCK).for_each(|part| player.fill(part));
        push(frames.as_flattened());
    });
}
