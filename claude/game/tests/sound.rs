use apex::game::Game;
use apex::input::{Command, Keyboard};
use apex::sim::{Car, Controls};
use apex::sound::{Chime, Player, Shared, Sound, State, Synth, Tyre};
use apex::track::{Surface, Track};
use std::f32::consts::TAU;
use std::sync::Arc;
use std::time::Instant;
use winit::keyboard::KeyCode;

const RATE: usize = 48_000;
const FRAME: usize = RATE / 60;

type Frames = Vec<[f32; 2]>;

fn rolling(speed: f32) -> State {
    State { speed, tyres: [Tyre { grounded: true, ..Default::default() }; 4], ..Default::default() }
}

fn revving(rpm: f32, throttle: f32) -> State {
    State { rpm, throttle, ..rolling(0.0) }
}

fn sliding(state: State, slip: f32) -> State {
    let tyres = state.tyres.map(|tyre| Tyre { slip, sliding: slip * 5.0, ..tyre });
    State { tyres, ..state }
}

fn on(state: State, surface: Surface, wheels: &[usize]) -> State {
    let mut tyres = state.tyres;
    wheels.iter().for_each(|k| tyres[*k].surface = surface);
    State { tyres, ..state }
}

fn play(synth: &mut Synth, seconds: f32, state: impl Fn(f32) -> State) -> Frames {
    let mut all = Vec::new();
    for k in 0..(seconds * 60.0).round() as usize {
        let mut block = vec![[0.0; 2]; FRAME];
        synth.fill(&state(k as f32 / 60.0), &mut block);
        all.extend(block);
    }
    all
}

fn settled(state: State, seconds: f32) -> Frames {
    let mut synth = Synth::new(RATE as f32);
    play(&mut synth, 0.8, |_| state);
    play(&mut synth, seconds, |_| state)
}

fn mono(frames: &[[f32; 2]]) -> Vec<f32> {
    frames.iter().map(|[l, r]| (l + r) * 0.5).collect()
}

fn level(frames: &[[f32; 2]]) -> f32 {
    (frames.iter().map(|[l, r]| (l * l + r * r) * 0.5).sum::<f32>() / frames.len() as f32).sqrt()
}

fn power(samples: &[f32], frequency: f32) -> f32 {
    let turn = TAU * frequency / RATE as f32;
    let factor = 2.0 * turn.cos();
    let (mut a, mut b) = (0.0f32, 0.0f32);
    for (k, sample) in samples.iter().enumerate() {
        let window = 0.5 - 0.5 * (TAU * k as f32 / samples.len() as f32).cos();
        let next = sample * window + factor * a - b;
        b = a;
        a = next;
    }
    (a * a + b * b - factor * a * b) / (samples.len() as f32).powi(2)
}

fn band(frames: &[[f32; 2]], low: f32, high: f32) -> f32 {
    let samples = mono(frames);
    let step = RATE as f32 / 4096.0;
    let bins = ((high - low) / step) as usize;
    let mut total = 0.0;
    for part in samples.chunks_exact(4096) {
        total += (0..bins).map(|k| power(part, low + k as f32 * step)).sum::<f32>();
    }
    (total / (samples.len() / 4096) as f32).sqrt()
}

fn dominant(frames: &[[f32; 2]], low: f32, high: f32) -> f32 {
    let samples = mono(frames);
    let count = ((high - low) / 2.0) as usize;
    (0..count).map(|k| low + k as f32 * 2.0).max_by(|a, b| power(&samples, *a).total_cmp(&power(&samples, *b))).unwrap()
}

fn jump(frames: &[[f32; 2]]) -> f32 {
    frames.windows(2).map(|pair| (pair[1][0] - pair[0][0]).abs().max((pair[1][1] - pair[0][1]).abs())).fold(0.0f32, f32::max)
}

fn snap(frames: &[[f32; 2]]) -> f32 {
    let bend = |side: usize| frames.windows(4).map(move |w| (w[3][side] - 3.0 * w[2][side] + 3.0 * w[1][side] - w[0][side]).abs());
    bend(0).chain(bend(1)).fold(0.0f32, f32::max)
}

#[test]
fn a_v6_is_heard_firing_three_times_every_crank_turn() {
    for throttle in [0.0, 1.0] {
        for rpm in [4000.0, 6000.0, 8000.0, 10_500.0, 12_400.0, 15_000.0] {
            let wanted = rpm / 60.0 * 3.0;
            let heard = dominant(&settled(revving(rpm, throttle), 0.4), 40.0, 5000.0);
            assert!((heard / wanted - 1.0).abs() < 0.015, "{rpm} rpm at throttle {throttle}: {heard} Hz instead of {wanted} Hz");
        }
    }
}

fn roughness(frames: &Frames, firing: f32) -> f32 {
    let samples = mono(frames);
    let (mut lines, mut between) = (0.0, 0.0);
    for order in 1..=4 {
        let centre = firing * order as f32;
        for k in -60..=60 {
            let away = k as f32 / 60.0 * firing * 0.5;
            *(if away.abs() < 9.0 { &mut lines } else { &mut between }) += power(&samples, centre + away);
        }
    }
    between / lines
}

#[test]
fn the_engine_is_as_rough_as_the_recorded_one() {
    for rpm in [8800.0, 10_500.0, 12_400.0] {
        let rough = roughness(&settled(revving(rpm, 1.0), 1.0), rpm / 20.0);
        println!("{rpm} rpm roughness {rough:.3}");
        assert!((0.1..1.5).contains(&rough), "{rpm}: {rough}");
    }
}

#[test]
fn a_held_engine_note_never_repeats_like_a_loop() {
    let samples = mono(&settled(revving(11_000.0, 1.0), 6.0));
    let part = 4096;
    let same = |a: usize, b: usize| {
        let (x, y) = (&samples[a..a + part], &samples[b..b + part]);
        let dot = |p: &[f32], q: &[f32]| p.iter().zip(q).map(|(p, q)| p * q).sum::<f32>();
        dot(x, y) / (dot(x, x) * dot(y, y)).sqrt()
    };
    let most = (RATE / 2..samples.len() - part).step_by(7).map(|b| same(0, b)).fold(0.0f32, f32::max);
    println!("likeness {most:.3}");
    assert!(most < 0.97, "{most}");
}

#[test]
fn a_full_rev_sweep_has_no_clicks_or_gaps() {
    let mut synth = Synth::new(RATE as f32);
    let sweep = |t: f32| 3500.0 + 11_500.0 * (1.0 - (t / 3.0 - 1.0).abs());
    let heard = play(&mut synth, 6.0, |t| revving(sweep(t), 1.0));
    let steady = [4000.0, 8000.0, 12_000.0, 15_000.0].map(|rpm| snap(&settled(revving(rpm, 1.0), 1.0))).into_iter().fold(0.0f32, f32::max);
    assert!(jump(&heard) < 0.35, "{}", jump(&heard));
    assert!(snap(&heard) < steady * 1.5, "{} against {steady}", snap(&heard));
    let quietest = heard[RATE / 2..].chunks_exact(RATE / 50).map(level).fold(f32::MAX, f32::min);
    assert!(quietest > 0.03, "{quietest}");
}

#[test]
fn sudden_changes_never_step_the_output() {
    let calm = State { gear: 3, ..revving(9000.0, 0.0) };
    let wild = sliding(State { rpm: 12_400.0, throttle: 1.0, speed: 80.0, gear: 4, ..rolling(80.0) }, 3.0);
    let cases = [
        ("throttle", calm, State { throttle: 1.0, ..calm }),
        ("upshift", State { throttle: 1.0, rpm: 12_400.0, ..calm }, State { throttle: 1.0, rpm: 10_800.0, gear: 4, ..calm }),
        ("downshift", calm, State { rpm: 10_800.0, gear: 2, ..calm }),
        ("teleport", wild, rolling(0.0)),
        ("everything", rolling(0.0), wild),
        ("kerb", rolling(70.0), on(rolling(70.0), Surface::Kerb, &[0, 1, 2, 3])),
        ("gravel", rolling(70.0), on(rolling(70.0), Surface::Gravel, &[0, 1, 2, 3])),
        ("crash", rolling(70.0), State { impact: 30.0, ..rolling(10.0) }),
    ];
    for (name, before, after) in cases {
        let mut synth = Synth::new(RATE as f32);
        let heard = play(&mut synth, 2.0, |t| if (0.8..1.4).contains(&t) { after } else { before });
        assert!(jump(&heard) < 0.35, "{name}: {}", jump(&heard));
        assert!(level(&heard) > 0.005, "{name} is silent");
    }
}

#[test]
fn full_throttle_is_louder_and_brighter_than_a_closed_one() {
    for rpm in [6000.0, 9000.0, 12_000.0] {
        let (open, closed) = (settled(revving(rpm, 1.0), 0.6), settled(revving(rpm, 0.0), 0.6));
        assert!(level(&open) > level(&closed) * 1.8, "{rpm}: {} against {}", level(&open), level(&closed));
        let bright = |frames: &Frames| band(frames, 2500.0, 8000.0) / band(frames, 100.0, 1500.0);
        assert!(bright(&open) > bright(&closed) * 1.3, "{rpm}: {} against {}", bright(&open), bright(&closed));
    }
}

#[test]
fn a_sliding_tyre_howls_and_a_gripping_one_does_not() {
    let howl = |slip| band(&settled(sliding(rolling(45.0), slip), 0.6), 600.0, 1400.0);
    let (rolling, working, lost) = (howl(0.1), howl(0.8), howl(1.6));
    assert!(working < lost * 0.35, "{working} against {lost}");
    assert!(rolling < lost * 0.2, "{rolling} against {lost}");
    assert!(rolling < working, "{rolling} against {working}");
}

#[test]
fn losing_grip_is_heard_over_the_engine_at_once() {
    let driving = State { rpm: 11_000.0, throttle: 1.0, gear: 3, ..rolling(45.0) };
    let mut synth = Synth::new(RATE as f32);
    let grip = play(&mut synth, 1.5, |_| sliding(driving, 0.7));
    let lost = play(&mut synth, 0.2, |_| sliding(driving, 1.8));
    let window = 4096;
    let before = band(&grip[grip.len() - window * 6..], 600.0, 1300.0);
    let after = band(&lost[RATE / 16..RATE / 16 + window], 600.0, 1300.0);
    assert!(after > before * 1.5, "{after} against {before}");
}

#[test]
fn a_standing_car_makes_no_wind_or_tyre_noise() {
    let quiet = settled(rolling(0.0), 0.5);
    let loudest = quiet.iter().flatten().fold(0.0f32, |most, sample| most.max(sample.abs()));
    assert!(loudest < 1e-4, "{loudest}");
    assert!(level(&settled(rolling(60.0), 0.5)) > 0.01);
    let idling = revving(3500.0, 0.0);
    let lifted = State { tyres: Default::default(), ..idling };
    assert_eq!(settled(idling, 0.3), settled(lifted, 0.3));
}

#[test]
fn wind_and_road_grow_with_speed() {
    let levels = [15.0, 40.0, 65.0, 92.0].map(|speed| level(&settled(rolling(speed), 1.0)));
    assert!(levels.windows(2).all(|pair| pair[1] > pair[0] * 1.3), "{levels:?}");
}

#[test]
fn a_kerb_beats_faster_at_speed_and_on_its_own_side() {
    let beat = |speed: f32| dominant(&settled(on(rolling(speed), Surface::Kerb, &[0]), 0.6), 20.0, 600.0);
    let (slow, quick) = (beat(25.0), beat(50.0));
    assert!((quick / slow - 2.0).abs() < 0.08, "{slow} Hz then {quick} Hz");
    let left = settled(on(rolling(50.0), Surface::Kerb, &[0, 2]), 0.6);
    let side = |k: usize| left.iter().map(|frame| frame[k] * frame[k]).sum::<f32>();
    assert!(side(0) > side(1) * 1.5, "{} against {}", side(0), side(1));
    assert!(level(&left) > level(&settled(rolling(50.0), 0.6)) * 2.0);
}

#[test]
fn loose_ground_sounds_unlike_the_road() {
    let wheels = [0, 1, 2, 3];
    let ground = |surface| settled(on(rolling(40.0), surface, &wheels), 0.8);
    let (road, grass, gravel) = (ground(Surface::Road), ground(Surface::Grass), ground(Surface::Gravel));
    assert!(level(&grass) > level(&road) * 1.4, "{} against {}", level(&grass), level(&road));
    assert!(level(&gravel) > level(&grass) * 1.2, "{} against {}", level(&gravel), level(&grass));
    let bright = |frames: &Frames| band(frames, 1500.0, 5000.0) / band(frames, 60.0, 600.0);
    assert!(bright(&gravel) > bright(&grass) * 1.5, "{} against {}", bright(&gravel), bright(&grass));
}

#[test]
fn an_upshift_cuts_the_engine_for_a_moment() {
    let mut synth = Synth::new(RATE as f32);
    let third = State { rpm: 12_400.0, throttle: 1.0, gear: 2, ..rolling(0.0) };
    let fourth = State { rpm: 10_800.0, gear: 3, ..third };
    let before = play(&mut synth, 1.0, |_| third);
    let after = play(&mut synth, 1.0, |_| fourth);
    let firing = |frames: &[[f32; 2]], low: f32, high: f32| {
        let samples = mono(frames);
        (0..40).map(|k| power(&samples, low + (high - low) * k as f32 / 39.0)).sum::<f32>().sqrt()
    };
    let at = |ms: usize| ms * RATE / 1000;
    let full = firing(&before[at(900)..at(925)], 450.0, 750.0);
    let cut = firing(&after[at(18)..at(43)], 450.0, 750.0);
    let back = firing(&after[at(150)..at(175)], 450.0, 750.0);
    assert!(cut < full * 0.5, "{cut} against {full}");
    assert!(back > full * 0.6, "{back} against {full}");
}

#[test]
fn a_downshift_blips_a_closed_throttle() {
    let mut synth = Synth::new(RATE as f32);
    let fifth = State { rpm: 8200.0, gear: 4, ..rolling(0.0) };
    let fourth = State { rpm: 9300.0, gear: 3, ..fifth };
    let before = play(&mut synth, 1.0, |_| fifth);
    let after = play(&mut synth, 1.0, |_| fourth);
    let blip = level(&after[RATE / 50..RATE / 10]);
    assert!(blip > level(&before[RATE / 2..]) * 1.4, "{blip}");
    assert!(level(&after[RATE / 2..]) < blip * 0.8);
}

#[test]
fn a_harder_hit_is_louder_and_is_heard_once() {
    let hit = |strength: f32| {
        let mut synth = Synth::new(RATE as f32);
        play(&mut synth, 0.5, |_| rolling(0.0));
        play(&mut synth, 1.5, |t| State { impact: strength * (-4.0 * t).exp(), ..rolling(0.0) })
    };
    let (light, heavy) = (hit(2.0), hit(20.0));
    let first = RATE / 5;
    assert!(level(&light[..first]) > 0.005, "{}", level(&light[..first]));
    assert!(level(&heavy[..first]) > level(&light[..first]) * 2.0);
    assert!(level(&heavy[RATE..]) < level(&heavy[..first]) * 0.02, "{}", level(&heavy[RATE..]));
}

#[test]
fn output_stays_in_range_for_absurd_inputs() {
    let odd = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 1e30, -1e30, f32::MIN_POSITIVE, 0.0, -5.0, 60_000.0];
    let mut synth = Synth::new(RATE as f32);
    let mut block = vec![[0.0; 2]; 333];
    for k in 0..odd.len() * odd.len() * 4 {
        let pick = |step: usize| odd[(k * step + k / odd.len()) % odd.len()];
        let surface = [Surface::Road, Surface::Kerb, Surface::Asphalt, Surface::Gravel, Surface::Grass][k % 5];
        let tyre = Tyre { slip: pick(2), sliding: pick(4), surface, grounded: k % 7 != 0 };
        let state = State { rpm: pick(1), throttle: pick(5), gear: [0, 7, usize::MAX][k % 3], speed: pick(7), impact: pick(8), tyres: [tyre; 4] };
        synth.fill(&state, &mut block);
        assert!(block.iter().flatten().all(|sample| sample.is_finite() && sample.abs() <= 1.0), "{state:?}");
    }
    play(&mut synth, 3.0, |_| revving(10_000.0, 1.0));
    let after = play(&mut synth, 0.4, |_| revving(10_000.0, 1.0));
    assert!((dominant(&after, 40.0, 5000.0) - 500.0).abs() < 8.0);
}

#[test]
fn the_same_drive_always_sounds_the_same_whatever_the_buffer() {
    let state = sliding(on(State { rpm: 9000.0, throttle: 0.7, impact: 4.0, ..rolling(50.0) }, Surface::Kerb, &[1]), 1.4);
    let render = |size: usize| {
        let mut synth = Synth::new(RATE as f32);
        let mut all = vec![[0.0; 2]; 9600];
        all.chunks_mut(size).for_each(|block| synth.fill(&state, block));
        all
    };
    let whole = render(9600);
    assert!(level(&whole) > 0.05);
    assert_eq!(whole, render(9600));
    assert_eq!(whole, render(37));
}

fn processor_seconds() -> Option<f64> {
    let text = std::fs::read_to_string("/proc/thread-self/schedstat").ok()?;
    Some(text.split_whitespace().next()?.parse::<f64>().ok()? * 1e-9)
}

#[test]
fn synthesis_is_many_times_faster_than_real_time() {
    let busy = sliding(on(State { rpm: 14_000.0, throttle: 1.0, ..rolling(80.0) }, Surface::Kerb, &[0, 1, 2, 3]), 1.5);
    let mut synth = Synth::new(RATE as f32);
    let mut block = vec![[0.0; 2]; 480];
    let mut slice = || {
        let (clock, worked) = (Instant::now(), processor_seconds());
        for k in 0..100 {
            synth.fill(&State { impact: (k % 50) as f32, ..busy }, &mut block);
        }
        1.0 / processor_seconds().zip(worked).map_or(clock.elapsed().as_secs_f64(), |(now, then)| now - then) as f32
    };
    let times = (0..10).map(|_| slice()).fold(0.0, f32::max);
    println!("{times:.0} times real time");
    assert!(times > 10.0 && level(&block) > 0.1, "{times}");
}

#[test]
fn a_real_car_is_read_as_quiet_at_rest_and_lost_in_a_slide() {
    let track = Track::aurora();
    let resting = State::of(&Car::on_grid(&track, 100.0, 0.0));
    assert_eq!(resting.speed, 0.0);
    assert!(resting.tyres.iter().all(|tyre| tyre.slip == 0.0 && tyre.sliding == 0.0));
    let mut game = Game::new(Some(200.0));
    let mut most = |controls: Controls, seconds: usize| {
        let mut most = 0.0f32;
        for _ in 0..seconds * 60 {
            game.advance(controls, 1.0 / 60.0);
            let state = State::of(&game.car);
            most = state.tyres.iter().map(|tyre| tyre.slip).fold(most, f32::max);
        }
        most
    };
    most(Controls { throttle: 0.5, ..Default::default() }, 4);
    let gripping = most(Controls { throttle: 0.1, ..Default::default() }, 1);
    let locked = most(Controls { brake: 1.0, steer: 1.0, ..Default::default() }, 1);
    assert!(gripping < 0.6 && locked > 1.3, "{gripping} then {locked}");
}

fn listen(player: &mut Player, shared: &Shared, seconds: f32, state: Option<State>) -> Frames {
    let mut all = Vec::new();
    for _ in 0..(seconds * 60.0) as usize {
        if let Some(state) = &state {
            shared.publish(state);
        }
        let mut block = vec![[0.0; 2]; FRAME];
        player.fill(&mut block);
        all.extend(block);
    }
    all
}

#[test]
fn volume_and_mute_reach_the_listener_without_a_click() {
    let state = Some(State { gear: 5, impact: 0.0, ..revving(11_000.0, 1.0) });
    let shared = Arc::new(Shared::default());
    let mut player = Player::new(RATE as f32, shared.clone());
    shared.set_volume(1.0);
    let full = listen(&mut player, &shared, 1.0, state);
    shared.set_volume(0.5);
    let half = listen(&mut player, &shared, 1.0, state);
    shared.set_muted(true);
    let muted = listen(&mut player, &shared, 1.0, state);
    shared.set_muted(false);
    let back = listen(&mut player, &shared, 1.0, state);
    shared.set_focused(false);
    let away = listen(&mut player, &shared, 1.0, state);
    let end = |frames: &Frames| level(&frames[RATE / 2..]);
    assert!((end(&half) / end(&full) - 0.5).abs() < 0.08, "{} against {}", end(&half), end(&full));
    assert!(end(&muted) < 1e-4 && end(&away) < 1e-4);
    assert!((end(&back) / end(&half) - 1.0).abs() < 0.2);
    let all = [full, half, muted, back, away].concat();
    assert!(jump(&all) < 0.35, "{}", jump(&all));
    for (asked, kept) in [(-3.0, 0.0), (0.3, 0.3), (9.0, 1.0), (f32::NAN, 0.0)] {
        shared.set_volume(asked);
        assert_eq!(shared.volume(), kept);
    }
}

#[test]
fn nothing_is_heard_before_the_race_or_while_it_is_not_running() {
    let shared = Arc::new(Shared::default());
    let mut player = Player::new(RATE as f32, shared.clone());
    let state = Some(revving(8000.0, 1.0));
    assert_eq!(level(&listen(&mut player, &shared, 0.5, None)), 0.0);
    assert!(level(&listen(&mut player, &shared, 1.0, state)) > 0.05);
    let stopped = listen(&mut player, &shared, 1.0, None);
    assert!(level(&stopped[RATE / 2..]) < 1e-4, "{}", level(&stopped[RATE / 2..]));
    assert!(level(&listen(&mut player, &shared, 1.0, state)) > 0.05);
}

#[test]
fn the_game_runs_with_or_without_a_sound_device() {
    let started = Instant::now();
    let sound = Sound::open();
    let car = Car::on_grid(&Track::aurora(), 100.0, 0.0);
    for _ in 0..20 {
        sound.follow(&car);
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(!sound.is_muted());
    assert!(sound.toggle_mute() && sound.is_muted());
    assert!(!sound.toggle_mute());
    drop(sound);
    assert!(started.elapsed().as_secs_f32() < 3.0);
}

#[test]
fn k_turns_the_sound_off_and_on() {
    assert_eq!(Keyboard::default().press(KeyCode::KeyK), Some(Command::Mute));
}

#[test]
fn menu_chimes_are_heard_without_a_race_and_end_quickly() {
    for chime in Chime::ALL.into_iter().filter(|chime| *chime != Chime::Start) {
        let shared = Arc::new(Shared::default());
        let mut player = Player::new(RATE as f32, shared.clone());
        assert_eq!(level(&listen(&mut player, &shared, 0.2, None)), 0.0);
        shared.ring(chime);
        let heard = listen(&mut player, &shared, 1.0, None);
        assert!(level(&heard[..RATE / 20]) > 1e-3, "{chime:?}");
        assert_eq!(level(&heard[RATE * 6 / 10..]), 0.0, "{chime:?}");
        assert!(heard.iter().flatten().all(|sample| sample.abs() < 0.2), "{chime:?}");
        shared.set_muted(true);
        shared.ring(chime);
        assert_eq!(level(&listen(&mut player, &shared, 0.5, None)), 0.0, "{chime:?}");
    }
}

fn tones(samples: &[f32], beat: f32) -> f32 {
    let near = |frequency: f32| {
        let away = (frequency / beat).round().max(1.0) * beat - frequency;
        away.abs() < 4.0
    };
    let bins = (0..620).map(|k| 40.0 + k as f32 * 2.0);
    let (mut line, mut all) = (0.0, 0.0);
    for frequency in bins {
        let here = power(samples, frequency);
        all += here;
        line += if near(frequency) { here } else { 0.0 };
    }
    line / all
}

#[test]
fn a_kerb_rattles_instead_of_humming() {
    for speed in [40.0, 60.0, 80.0] {
        let kerb = settled(on(rolling(speed), Surface::Kerb, &[0, 2]), 1.0);
        let samples: Vec<f32> = kerb.iter().map(|frame| frame[0]).collect();
        let hum = tones(&samples, speed / apex::track::KERB_PITCH);
        let parts: Vec<f32> = kerb.chunks(RATE / 25).map(level).collect();
        let mean = parts.iter().sum::<f32>() / parts.len() as f32;
        let sway = (parts.iter().map(|part| (part - mean).powi(2)).sum::<f32>() / parts.len() as f32).sqrt() / mean;
        let deep = band(&kerb, 40.0, 250.0) / band(&kerb, 600.0, 3000.0);
        println!("{speed} m/s: tones {hum:.2}, sway {sway:.2}, deep {deep:.2}, level {:.3}, jump {:.3}", level(&kerb), jump(&kerb));
        assert!(hum < 0.35, "{speed}: {hum} of the sound is a steady note");
        assert!(sway > 0.12, "{speed}: every ridge sounds the same, {sway}");
        assert!(deep > 1.5, "{speed}: thin, {deep}");
    }
}
