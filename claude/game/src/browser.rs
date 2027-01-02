use crate::game::View;
use crate::light::Effects;
use crate::menu::{Asked, Page};
use crate::track::Track;
use crate::window::{run, Launch};
use std::cell::RefCell;
use wasm_bindgen::prelude::*;
use wgpu::*;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = apexPage)]
    fn say(line: &str);
    #[wasm_bindgen(js_namespace = apexPage)]
    fn fail(reason: &str);
    #[wasm_bindgen(js_namespace = apexPage)]
    fn option(name: &str) -> Option<String>;
}

pub struct Ready {
    pub instance: Instance,
    pub adapter: Adapter,
    pub device: Device,
    pub queue: Queue,
}

thread_local! {
    static READY: RefCell<Option<Ready>> = const { RefCell::new(None) };
}

pub fn log(line: &str) {
    say(line);
}

pub fn stop(reason: &str) {
    fail(reason);
}

pub fn ready() -> Option<(Instance, Adapter, Device, Queue)> {
    READY.with(|ready| ready.borrow().as_ref().map(|ready| (ready.instance.clone(), ready.adapter.clone(), ready.device.clone(), ready.queue.clone())))
}

async fn prepare() -> Result<(), String> {
    let instance = Instance::new(&InstanceDescriptor { backends: Backends::BROWSER_WEBGPU, ..Default::default() });
    let adapter = instance
        .request_adapter(&RequestAdapterOptions { power_preference: PowerPreference::HighPerformance, ..Default::default() })
        .await
        .map_err(|error| format!("이 브라우저에서는 3D 그래픽(WebGPU)을 쓸 수 없습니다. 아이폰은 iOS 26 이상의 Safari, 안드로이드는 최신 Chrome에서 열어 주세요.\n{error}"))?;
    let (device, queue) = crate::gpu::request(&adapter).await.map_err(|error| error.to_string())?;
    READY.with(|ready| *ready.borrow_mut() = Some(Ready { instance, adapter, device, queue }));
    Ok(())
}

fn launch() -> Result<Launch, String> {
    let drive = option("drive").is_some();
    let page = option("page").map(|name| Page::named(&name)).transpose()?;
    Ok(Launch {
        size: (1280, 720),
        start: None,
        view: View::Chase,
        behind: false,
        grid: option("grid").and_then(|grid| grid.parse().ok()).unwrap_or(1),
        hud: true,
        autopilot: option("auto").is_some(),
        trace: false,
        drop_device: None,
        proving: false,
        cast: Vec::new(),
        duel: None,
        growth: Default::default(),
        omen: None,
        pads: None,
        effects: Effects::without(&option("without").unwrap_or_default())?,
        track: option("track").map(|name| Track::named(&name)).transpose()?,
        asked: Asked { quality: option("quality"), ..Default::default() },
        fresh: page.is_none() && !drive,
        menu: page.or((!drive).then_some(Page::Main)),
    })
}

pub fn begin() {
    std::panic::set_hook(Box::new(|details| fail(&details.to_string())));
    wasm_bindgen_futures::spawn_local(async {
        if let Err(reason) = prepare().await.and_then(|_| launch()).and_then(run) {
            fail(&reason);
        }
    });
}
