use crate::sim::TICK;

pub const WARNINGS: u32 = 3;
pub const PENALTY: f32 = 5.0;
pub const ONE_COMPOUND: f32 = 30.0;
pub const SHOWN: f32 = 4.0;
pub const CUT: f32 = 1.0;
const BRIEF: f32 = 0.25;
const CRAWLING: f32 = 14.0;
const AGAINST: f32 = -3.0;
const TOLD: f32 = 1.5;
const TURNED: f32 = 6.0;
const RECKLESS: f32 = 15.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Verdict {
    Warned(u32),
    Penalised(u32),
    WrongWay,
    CausedCollision,
    JumpStart,
    PassedUnderYellow,
    OneCompound,
}

#[derive(Clone, Default, Debug)]
pub struct Conduct {
    pub warnings: u32,
    pub penalty: f32,
    pub last: Option<(Verdict, f32)>,
    pub strict: bool,
    off: f32,
    counted: bool,
    against: f32,
}

impl Conduct {
    fn tell(&mut self, verdict: Verdict) {
        self.last = Some((verdict, SHOWN));
    }

    pub fn advance(&mut self, outside: bool, speed: f32, along: f32) -> bool {
        if let Some((_, left)) = &mut self.last {
            *left -= TICK;
            if *left <= 0.0 {
                self.last = None;
            }
        }
        if outside && speed > CRAWLING {
            self.off += TICK;
        } else if !outside {
            (self.off, self.counted) = (0.0, false);
        }
        if self.off > BRIEF && !self.counted {
            self.counted = true;
            self.warnings += 1;
            if self.strict {
                self.penalty += CUT;
                self.tell(Verdict::Penalised(CUT as u32));
            } else if self.warnings > WARNINGS {
                self.penalty += PENALTY;
                self.tell(Verdict::Penalised(PENALTY as u32));
            } else {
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

    pub fn unchanged(&mut self) {
        self.penalty += ONE_COMPOUND;
        self.tell(Verdict::OneCompound);
    }

    pub fn jumped(&mut self) {
        self.penalty += PENALTY;
        self.tell(Verdict::JumpStart);
    }

    pub fn rammed(&mut self, closing: f32, brake: f32, other: f32) {
        if closing > RECKLESS && brake < 0.1 && other > RECKLESS {
            self.penalty += PENALTY;
            self.tell(Verdict::CausedCollision);
        }
    }
}
