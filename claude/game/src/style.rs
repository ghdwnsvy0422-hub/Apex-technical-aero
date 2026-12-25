use crate::setup::{Setup, TRIMS};
use serde::Deserialize;

const SHIFT: f32 = 1.0;
const LEAST: f32 = -2.8;
const MOST: f32 = 2.8;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Style {
    #[default]
    Even,
    Straights,
    Bends,
    Tyres,
    Attack,
}

impl Style {
    pub const ALL: [Style; 5] = [Style::Even, Style::Straights, Style::Bends, Style::Tyres, Style::Attack];

    pub fn name(self) -> &'static str {
        ["균형형", "직선형", "코너형", "절약형", "추월형"][self as usize]
    }

    pub fn strength(self) -> &'static str {
        ["약점이 없는 차입니다", "직선이 빠른 차입니다", "코너가 빠른 차입니다", "타이어가 오래가는 차입니다", "부스트가 강한 차입니다"][self as usize]
    }

    pub fn chased(self) -> &'static str {
        ["부스트를 쓰세요", "브레이크에서 붙으세요", "직선에서 부스트를 쓰세요", "지금 앞서야 편합니다", "부스트가 빌 때 넘으세요"][self as usize]
    }

    pub fn chasing(self) -> &'static str {
        ["안쪽을 막으세요", "직선에서 안쪽을 막으세요", "코너 안쪽을 막으세요", "끝까지 따라옵니다. 안쪽을 막으세요", "부스트가 옵니다. 안쪽을 막으세요"][self as usize]
    }

    pub fn on(self, right: Setup) -> Setup {
        match self {
            Style::Even => right,
            Style::Straights => trimmed(right, -SHIFT),
            Style::Bends => trimmed(right, SHIFT),
            Style::Tyres => Setup { suspension: (right.suspension + 1).min(2), energy: 2, ..right },
            Style::Attack => Setup { energy: 0, ..right },
        }
    }
}

fn load(aero: usize, wing: f32) -> f32 {
    2.0 * (aero as f32 - 1.0) + 0.8 * wing
}

fn trimmed(right: Setup, shift: f32) -> Setup {
    let wanted = (load(right.aero, right.wing) + shift).clamp(LEAST, MOST);
    let miss = |setup: &Setup| (load(setup.aero, setup.wing) - wanted).abs() + if setup.aero == right.aero { 0.0 } else { 0.05 };
    (0..3).flat_map(|aero| TRIMS.map(|wing| Setup { aero, wing, ..right })).min_by(|a, b| miss(a).total_cmp(&miss(b))).unwrap_or(right)
}
