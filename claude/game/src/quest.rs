use crate::championship::Championship;
use crate::lesson::{AFTER, LESSONS};
use crate::profile::Profile;

const SETTLED: u32 = 3;

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Quest {
    Lesson(usize),
    #[default]
    Found,
    Round,
}

impl Quest {
    pub fn of(profile: &Profile) -> Quest {
        if let Some(season) = &profile.championship {
            return if season.is_over() { Quest::Found } else { Quest::Round };
        }
        let mut lesson = Some(0);
        for _ in 0..LESSONS {
            let Some(number) = lesson.filter(|_| profile.races == 0 || profile.races < SETTLED && !profile.lessons.is_empty()) else { break };
            if !profile.lessons.contains(&number) {
                return Quest::Lesson(number);
            }
            lesson = AFTER[number];
        }
        Quest::Found
    }

    pub fn title(self) -> &'static str {
        match self {
            Quest::Lesson(0) => "운전 배우기",
            Quest::Lesson(1) => "짧은 레이스 해 보기",
            Quest::Lesson(2) => "예선과 피트 배우기",
            Quest::Lesson(_) => "부품 바꿔 보기",
            Quest::Found => "시즌 시작하기",
            Quest::Round => "다음 그랑프리",
        }
    }

    pub fn detail(self, season: Option<&Championship>, circuit: &str) -> String {
        match (self, season) {
            (Quest::Lesson(0), _) => "혼자 달리며 3분 만에 익힙니다".into(),
            (Quest::Lesson(1), _) => "느린 상대 셋과 두 바퀴".into(),
            (Quest::Lesson(2), _) => "한 판을 처음부터 끝까지".into(),
            (Quest::Lesson(_), _) => "차가 스스로 달려 기록을 비교합니다".into(),
            (Quest::Round, Some(season)) if season.done() == 0 => format!("{circuit}, {}경기 가운데 첫 경기", season.circuits.len()),
            (Quest::Round, Some(season)) => format!("{circuit}, {}/{}경기, 지금 {}위", season.done() + 1, season.circuits.len(), season.standing()),
            _ => "그랑프리를 돌며 챔피언에 도전합니다".into(),
        }
    }
}
