use crate::sim::TICK;

pub const WARNINGS: u32 = 3;
pub const PENALTY: f32 = 5.0;
pub const MILD: f32 = 20.0;
pub const ONE_COMPOUND: f32 = 30.0;
pub const SHOWN: f32 = 4.0;
pub const CUT: f32 = 1.0;
const BRIEF: f32 = 0.25;
const CRAWLING: f32 = 14.0;
const AGAINST: f32 = -3.0;
const TOLD: f32 = 1.5;
const TURNED: f32 = 6.0;
const STANDING: f32 = 5.0;
const CARELESS: f32 = 8.0;
const RECKLESS: f32 = 12.0;
const VIOLENT: f32 = 20.0;
const BRAKING: f32 = 0.15;
const BESIDE: f32 = 0.5;
const SAVED: f32 = 0.3;
const HASTY: f32 = 0.5;
const LENIENT: f32 = 0.02;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Verdict {
    Warned(u32),
    Penalised(u32),
    Pardoned,
    WrongWay,
    Gained(u32),
    CausedCollision(u32),
    JumpStart,
    PassedUnderYellow,
    TooFast(u32),
    OneCompound,
}

#[derive(Clone, Default, Debug)]
pub struct Conduct {
    pub warnings: u32,
    pub penalty: f32,
    pub last: Option<(Verdict, f32)>,
    pub strict: bool,
    pub mild: bool,
    off: f32,
    counted: bool,
    charged: bool,
    saved: f32,
    against: f32,
    hasty: f32,
    fined: f32,
}

impl Conduct {
    fn tell(&mut self, verdict: Verdict) {
        self.last = Some((verdict, SHOWN));
    }

    pub fn advance(&mut self, outside: bool, speed: f32, along: f32, usual: f32) -> bool {
        if let Some((_, left)) = &mut self.last {
            *left -= TICK;
            if *left <= 0.0 {
                self.last = None;
            }
        }
        if outside && speed > CRAWLING {
            self.off += TICK;
        }
        if outside {
            self.saved += usual - TICK;
        } else if self.off > 0.0 || self.saved != 0.0 {
            if self.saved > SAVED && !self.charged && !matches!(self.last, Some((Verdict::Gained(_), _))) {
                let cost = if self.strict { (self.saved + CUT).ceil() } else { PENALTY.max((self.saved + CUT).ceil()) };
                self.penalty += cost;
                self.tell(Verdict::Gained(cost as u32));
            } else if self.saved <= SAVED && self.mild && !self.strict && self.counted && self.warnings > WARNINGS {
                self.tell(Verdict::Pardoned);
            }
            (self.off, self.saved, self.counted, self.charged) = (0.0, 0.0, false, false);
        }
        if self.off > BRIEF && !self.counted {
            self.counted = true;
            self.warnings += 1;
            self.charged = !self.strict && !self.mild && self.warnings > WARNINGS;
            if self.strict {
                self.penalty += CUT;
                self.tell(Verdict::Penalised(CUT as u32));
            } else if self.warnings > WARNINGS && !self.mild {
                self.penalty += PENALTY;
                self.tell(Verdict::Penalised(PENALTY as u32));
            } else if self.warnings <= WARNINGS {
                self.tell(Verdict::Warned(self.warnings));
            }
        }
        self.against = if along < AGAINST { self.against + TICK } else { 0.0 };
        if self.against > TOLD {
            self.tell(Verdict::WrongWay);
        }
        let turned = self.against > TURNED;
        if turned {
            self.against = 0.0;
        }
        turned
    }

    pub fn passed(&mut self) {
        if !matches!(self.last, Some((Verdict::PassedUnderYellow, _))) {
            self.penalty += PENALTY;
            self.tell(Verdict::PassedUnderYellow);
        }
    }

    pub fn hurried(&mut self, over: Option<f32>) {
        let Some(over) = over else {
            (self.hasty, self.fined) = (0.0, 0.0);
            return;
        };
        self.hasty = (self.hasty + (over - LENIENT).max(-0.1) * TICK).max(0.0);
        let owed = PENALTY + (self.hasty - HASTY).floor();
        if self.hasty >= HASTY && owed > self.fined {
            self.penalty += owed - self.fined;
            self.fined = owed;
            self.tell(Verdict::TooFast(owed as u32));
        }
    }

    pub fn unchanged(&mut self) {
        self.penalty += ONE_COMPOUND;
        self.tell(Verdict::OneCompound);
    }

    pub fn jumped(&mut self) {
        self.penalty += PENALTY;
        self.tell(Verdict::JumpStart);
    }

    pub fn rammed(&mut self, closing: f32, brake: f32, other: f32, overlap: f32) {
        if other < STANDING || overlap > BESIDE {
            return;
        }
        let cost = match closing {
            c if c > VIOLENT => PENALTY * 2.0,
            c if c > RECKLESS || c > CARELESS && brake < BRAKING => PENALTY,
            _ => return,
        };
        self.penalty += cost;
        self.tell(Verdict::CausedCollision(cost as u32));
    }
}
