use crate::canvas::Area;
use crate::menu::{Item, Menu, Page};
use crate::pages::{rim, slots};
use glam::Vec2;
use std::cell::RefCell;
use std::collections::HashMap;

const ENTER: f32 = 0.34;
const STAGGER: f32 = 0.022;
const FOCUS_RATE: f32 = 22.0;
const RIM_RATE: f32 = 13.0;
const VALUE_RATE: f32 = 11.0;
const TRACE: f32 = 1.3;
const LAP: f32 = 7.0;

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
    time: f32,
    share: f32,
    still: bool,
    values: RefCell<HashMap<Item, f32>>,
}

pub fn ease(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

impl Flow {
    pub fn settled() -> Flow {
        Flow { still: true, ..Default::default() }
    }

    pub fn advance(&mut self, menu: &Menu, size: Vec2, dt: f32) {
        self.still = !menu.settings.shake;
        self.time += dt;
        let page = menu.page();
        let depth = menu.depth();
        if page != self.page {
            self.side = if depth < self.depth { -1.0 } else { 1.0 };
            (self.page, self.depth, self.age, self.bar) = (page, depth, 0.0, None);
            self.values.borrow_mut().clear();
            self.drawn = 0.0;
        }
        self.age += dt;
        if menu.circuit().id != self.circuit {
            self.circuit = menu.circuit().id.clone();
            self.drawn = 0.0;
        }
        self.drawn += dt;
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
