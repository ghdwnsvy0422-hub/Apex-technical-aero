use crate::driver::LapTimer;
use crate::setup::Setup;

pub const CIRCUIT: &str = "budapest";
pub const CHOICES: usize = 3;
const PART: usize = 0;
const WATCHED: usize = 4;
const SKIPPED: usize = 40;
const FELT: f32 = 0.05;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stage {
    Driving,
    Choosing,
}

pub struct Tryout {
    pub stage: Stage,
    pub chosen: usize,
    pub laps: [Option<f32>; CHOICES],
    pub before: Option<f32>,
    fitted: Option<Setup>,
    hurried: bool,
}

impl Default for Tryout {
    fn default() -> Tryout {
        let mut tryout = Tryout { stage: Stage::Choosing, chosen: 0, laps: [None; CHOICES], before: None, fitted: None, hurried: false };
        tryout.drive();
        tryout
    }
}

impl Tryout {
    fn drive(&mut self) {
        let mut setup = Setup::default();
        setup.set(PART, self.chosen);
        (self.stage, self.fitted, self.hurried) = (Stage::Driving, Some(setup), false);
    }

    pub fn order(&mut self) -> Option<Setup> {
        self.fitted.take()
    }

    pub fn pace(&self) -> usize {
        match self.stage {
            Stage::Driving if self.hurried => SKIPPED,
            Stage::Driving => WATCHED,
            Stage::Choosing => 1,
        }
    }

    pub fn watch(&mut self, timer: &LapTimer) {
        let Some(lap) = timer.last.filter(|_| self.stage == Stage::Driving && self.fitted.is_none()) else { return };
        self.laps[self.chosen] = Some(lap);
        self.stage = Stage::Choosing;
    }

    pub fn turn(&mut self, by: i32) {
        if self.stage == Stage::Choosing {
            self.chosen = (self.chosen as i32 + by).rem_euclid(CHOICES as i32) as usize;
        }
    }

    pub fn accept(&mut self) -> bool {
        match self.stage {
            Stage::Driving => self.hurried = true,
            Stage::Choosing if self.laps[self.chosen].is_some() => return !self.is_learnt(),
            Stage::Choosing => {
                self.before = self.quickest().map(|(_, lap)| lap);
                self.drive();
            }
        }
        true
    }

    pub fn quickest(&self) -> Option<(usize, f32)> {
        self.laps.iter().enumerate().filter_map(|(k, lap)| Some((k, (*lap)?))).min_by(|a, b| a.1.total_cmp(&b.1))
    }

    pub fn is_learnt(&self) -> bool {
        self.stage == Stage::Choosing && self.laps[0].zip(self.quickest()).is_some_and(|(first, (_, best))| best < first - FELT)
    }
}
