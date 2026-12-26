use crate::canvas::Area;
use crate::hall::Look;
use crate::menu::{Item, Menu, Page, Press};
use crate::pages::{rim, slots};
use crate::setup::Setup;
use glam::Vec2;
use std::cell::RefCell;
use std::collections::HashMap;

const ENTER: f32 = 0.34;
const STAGGER: f32 = 0.022;
const FOCUS_RATE: f32 = 22.0;
const RIM_RATE: f32 = 13.0;
const VALUE_RATE: f32 = 11.0;
const LOOK_RATE: f32 = 3.6;
const TRACE: f32 = 1.3;
const LAP: f32 = 7.0;
const HOLD: f32 = 0.17;
const BEAT: f32 = 0.10;
const REVEAL: f32 = 0.30;
const BLOW: f32 = 0.46;
const JOLT_RATE: f32 = 11.0;

#[derive(Default)]
pub struct Flow {
    page: Option<Page>,
    depth: usize,
    age: f32,
    side: f32,
    bar: Option<Vec2>,
    rim: Option<f32>,
    circuit: String,
    drawn: f32,
    fought: Option<(Setup, Setup)>,
    fight: f32,
    time: f32,
    share: f32,
    still: bool,
    values: RefCell<HashMap<Item, f32>>,
    held: Option<Press>,
    struck: Option<(Area, f32)>,
    sweep: Option<(f32, f32)>,
    item: Option<Item>,
    jolt: f32,
    look: Look,
}

pub fn ease(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

const FIGHT: f32 = 5.0;

impl Flow {
    pub fn settled() -> Flow {
        Flow { still: true, ..Default::default() }
    }

    pub fn hold(&mut self, menu: &Menu, size: Vec2, press: Press) -> bool {
        if self.still || !matches!(press, Press::Accept | Press::Back) {
            return false;
        }
        if press == Press::Accept {
            self.struck = slots(size, menu).into_iter().find(|slot| Some(slot.item) == menu.item()).map(|slot| (slot.area, 0.0));
        }
        if !menu.turns(press) {
            return false;
        }
        let side = if press == Press::Back || menu.item() == Some(Item::Back) { -1.0 } else { 1.0 };
        let wait = if press == Press::Accept { BEAT / HOLD } else { 0.0 };
        (self.held, self.sweep) = (Some(press), Some((-wait, side)));
        true
    }

    pub fn is_held(&self) -> bool {
        self.held.is_some()
    }

    pub fn hurry(&mut self) -> Option<Press> {
        let held = self.held.take()?;
        self.struck = None;
        self.sweep = self.sweep.map(|(_, side)| (1.0, side));
        Some(held)
    }

    pub fn tap(&mut self) {
        self.jolt = 1.0;
    }

    pub fn blow(&self) -> Option<(Area, f32)> {
        self.struck.filter(|_| !self.still)
    }

    pub fn wipe(&self) -> Option<(f32, f32)> {
        self.sweep.filter(|(phase, _)| !self.still && *phase >= 0.0)
    }

    pub fn jolt(&self) -> f32 {
        if self.still { 0.0 } else { self.jolt }
    }

    fn sweep(&mut self, dt: f32) -> Option<Press> {
        self.jolt *= (-dt * JOLT_RATE).exp();
        self.struck = self.struck.map(|(area, age)| (area, age + dt)).filter(|(_, age)| *age < BLOW);
        let (phase, side) = self.sweep?;
        if self.held.is_some() {
            let phase = (phase + dt / HOLD).min(1.0);
            self.sweep = Some((phase, side));
            if phase < 1.0 {
                return None;
            }
            self.struck = None;
            return self.held.take();
        }
        self.sweep = Some((phase + dt / REVEAL, side)).filter(|(phase, _)| *phase < 2.0);
        None
    }

    pub fn advance(&mut self, menu: &Menu, size: Vec2, dt: f32) -> Option<Press> {
        self.still = !menu.settings.shake;
        let due = self.sweep(dt);
        self.time += dt;
        let page = menu.page();
        let depth = menu.depth();
        if page != self.page {
            self.side = if depth < self.depth { -1.0 } else { 1.0 };
            (self.page, self.depth, self.age, self.bar) = (page, depth, 0.0, None);
            self.values.borrow_mut().clear();
            self.drawn = 0.0;
            self.item = menu.item();
        }
        if menu.item() != self.item {
            self.item = menu.item();
            self.jolt = 1.0;
        }
        self.age += dt;
        if menu.circuit().id != self.circuit {
            self.circuit = menu.circuit().id.clone();
            self.drawn = 0.0;
        }
        self.drawn += dt;
        let fought = menu.shift().map(|(own, before, _)| (*own, *before));
        self.fight = if fought == self.fought { self.fight + dt } else { 0.0 };
        self.fought = fought;
        self.look = self.look.towards(Look::at(menu.item()), 1.0 - (-dt * LOOK_RATE).exp());
        self.share = 1.0 - (-dt * VALUE_RATE).exp();
        let goal = slots(size, menu).into_iter().find(|slot| Some(slot.item) == menu.item()).map(|slot| Vec2::new(slot.area.y, slot.area.h));
        if let Some(goal) = page.map(rim) {
            let from = self.rim.unwrap_or(goal);
            self.rim = Some(from + (goal - from) * (1.0 - (-dt * RIM_RATE).exp()));
        }
        self.bar = match (self.bar, goal) {
            (Some(bar), Some(goal)) => Some(bar.lerp(goal, 1.0 - (-dt * FOCUS_RATE).exp())),
            (_, goal) => goal,
        };
        due
    }

    pub fn look(&self) -> Look {
        self.look
    }

    pub fn enter(&self, order: usize) -> (f32, f32) {
        if self.still {
            return (0.0, 1.0);
        }
        let share = ease((self.age - order as f32 * STAGGER) / ENTER);
        (self.side * (1.0 - share), share)
    }

    pub fn grow(&self) -> f32 {
        if self.still { 1.0 } else { ease(self.age / (ENTER * 2.5)) }
    }

    pub fn focus(&self, area: Area) -> Area {
        match self.bar.filter(|_| !self.still) {
            Some(bar) => Area { y: bar.x, h: bar.y, ..area },
            None => area,
        }
    }

    pub fn rim(&self, page: Page) -> f32 {
        self.rim.filter(|_| !self.still).unwrap_or(rim(page))
    }

    pub fn glide(&self, item: Item, goal: f32) -> f32 {
        if self.still {
            return goal;
        }
        let mut values = self.values.borrow_mut();
        let value = values.entry(item).or_insert(0.0);
        *value += (goal - *value) * self.share;
        *value
    }

    pub fn fought(&self) -> f32 {
        if self.still { 1.0 } else { (self.fight / FIGHT).min(1.0) }
    }

    pub fn traced(&self) -> f32 {
        if self.still {
            return 1.0;
        }
        let t = (self.drawn / TRACE).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    }

    pub fn lapped(&self) -> f32 {
        if self.still { 0.62 } else { ((self.drawn - TRACE).max(0.0) / LAP).fract() }
    }

    pub fn seconds(&self) -> f32 {
        self.time
    }
}
