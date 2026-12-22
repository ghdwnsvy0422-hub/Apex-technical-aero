use apex::feel::Feel;
use apex::game::Game;
use apex::menu::circuits;
use apex::profile::Profile;
use apex::radio::Radio;
use apex::sound::Stage;
use apex::track::Track;
use std::time::Instant;

const FRAME: f32 = 1.0 / 60.0;
const LONGEST: usize = 60 * 900;

fn resident() -> f32 {
    let text = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let line = text.lines().find(|line| line.starts_with("VmRSS")).unwrap_or_default();
    line.split_whitespace().nth(1).and_then(|size| size.parse::<f32>().ok()).unwrap_or(0.0) / 1024.0
}

fn main() {
    let mut words = std::env::args().skip(1).map(|word| word.parse::<usize>().expect("a number"));
    let (from, count) = (words.next().unwrap_or(0), words.next().unwrap_or(10));
    let ids: Vec<&str> = circuits().iter().map(|circuit| circuit.id.as_str()).collect();
    let mut profile = Profile::default();
    let (mut radio, mut feel, mut stage) = (Radio::default(), Feel::default(), Stage::default());
    let (mut said, mut worst) = (0, 0.0f32);
    for round in from..from + count {
        let clock = Instant::now();
        let id = ids[round * 7 % ids.len()];
        let mut game = Game::on(Track::named(id).expect("a circuit"), None);
        game.autopilot = true;
        game.begin(8, [30.0, 60.0, 90.0][round % 3], 1 + (round % 2) as u32, round as u32, round % 4 == 0);
        game.proceed();
        let mut frames = 0;
        let mut hardest = 0.0f32;
        let outcome = loop {
            game.advance(Default::default(), FRAME);
            said += radio.listen(&game, FRAME) as usize;
            let push = feel.watch(&game.car, FRAME);
            assert!(push.turn.is_finite() && push.low.is_finite() && push.high.is_finite());
            stage.watch(&game);
            hardest = hardest.max(game.car.impact);
            frames += 1;
            if let Some(outcome) = game.outcome() {
                break outcome;
            }
            assert!(frames < LONGEST, "round {round} at {id} never ended");
        };
        profile.finish(&outcome, round % 3 == 0);
        worst = worst.max(hardest);
        println!("{round} {id} P{}/{} {:.0} s race in {:.1} s hit {hardest:.1} said {said} memory {:.0} MB", outcome.place, outcome.of, frames as f32 * FRAME, clock.elapsed().as_secs_f32(), resident());
    }
    println!("done {count} rounds, hardest {worst:.1}, credits {}, memory {:.0} MB", profile.wallet.credits, resident());
}
