use crate::track::mix;
use super::tone::{pulse, smooth, Decay, Ease, Filter, Glide, Hiss, Noise, Wander, Wave};
use super::recording::Recording;
use super::State;

const FIRINGS_PER_TURN: f32 = 3.0;
const LIMIT: f32 = 15_000.0;
const CYLINDERS: [f32; 6] = [1.11, 0.87, 1.14, 0.91, 1.09, 0.85];
const UNEVEN: f32 = 0.03;
const JITTER: f32 = 0.006;
const CUT_SECONDS: f32 = 0.045;
const BLIP_SECONDS: f32 = 0.070;
const STUTTER: f32 = 22.0;
const STUTTER_CUT: f32 = 0.42;
const STUTTER_LOAD: f32 = 0.7;
const CRACK: f32 = 0.04;
const LEVEL: f32 = 0.30;
const RECORDED: f32 = 1.15;
const BODY: f32 = 0.9;
const AIR: f32 = 1.6;
const FORMANTS: [(f32, f32, f32); 3] = [(420.0, 0.5, 0.9), (1700.0, 1.1, 0.35), (3500.0, 1.0, 1.9)];
const MOTOR_ORDER: f32 = 11.4;
const FINAL_TEETH: f32 = 28.0;
const ECHO: usize = 1024;
const ECHOES: [usize; 2] = [331, 457];
const ECHO_LEVEL: f32 = 0.22;

#[derive(Clone, Copy, Default)]
struct Fire {
    age: f32,
    strength: f32,
    pop: f32,
}

pub struct Engine {
    rate: f32,
    revs: Ease,
    load: Ease,
    speed: Ease,
    gate: Ease,
    boost: Glide,
    fires: [Fire; 2],
    interval: f32,
    cylinder: usize,
    noise: Noise,
    gear: Option<usize>,
    cut: f32,
    blip: f32,
    bark: bool,
    limited: bool,
    beat: Wave,
    rumble: [Filter; 2],
    formants: [Filter; 3],
    muffler: Filter,
    breath: Hiss,
    valve: Hiss,
    knock: Decay,
    clack: Decay,
    thud: Wave,
    dogs: Hiss,
    whistle: Wave,
    motor: [Wave; 2],
    mesh: [Wave; 2],
    flutter: Wander,
    recording: Recording,
    body: Filter,
    air: Filter,
    choke: Filter,
    echo: Vec<f32>,
    head: usize,
}

impl Engine {
    pub fn new(rate: f32) -> Engine {
        Engine {
            rate,
            revs: Ease::new(rate, 0.022),
            load: Ease::new(rate, 0.030),
            speed: Ease::new(rate, 0.040),
            gate: Ease::new(rate, 0.007),
            boost: Glide::new(rate, 0.30),
            fires: [Fire::default(); 2],
            interval: 1.0,
            cylinder: 0,
            noise: Noise::new(11),
            gear: None,
            cut: 0.0,
            blip: 0.0,
            bark: false,
            limited: false,
            beat: Wave::new(0.0),
            rumble: std::array::from_fn(|_| Filter::new(rate, 45.0, 0.7)),
            formants: FORMANTS.map(|(hertz, sharpness, _)| Filter::new(rate, hertz, sharpness)),
            muffler: Filter::new(rate, 1500.0, 0.7),
            breath: Hiss::new(rate, 12, 2600.0, 0.6),
            valve: Hiss::new(rate, 13, 4200.0, 0.9),
            knock: Decay::new(rate, 0.002, 0.030),
            clack: Decay::new(rate, 0.0006, 0.006),
            thud: Wave::new(0.0),
            dogs: Hiss::new(rate, 14, 2900.0, 1.2),
            whistle: Wave::new(0.3),
            motor: [Wave::new(0.1), Wave::new(0.6)],
            mesh: [Wave::new(0.2), Wave::new(0.8)],
            flutter: Wander::new(rate, 15, 7.0),
            recording: Recording::new(rate),
            body: Filter::new(rate, 170.0, 0.8),
            air: Filter::new(rate, 3000.0, 0.6),
            choke: Filter::new(rate, 1500.0, 0.7),
            echo: vec![0.0; ECHO],
            head: 0,
        }
    }

    pub fn shift(&mut self, gear: usize) {
        match self.gear.replace(gear) {
            Some(old) if old < gear => {
                self.cut = CUT_SECONDS * self.rate;
                self.blip = 0.0;
                self.bark = true;
                self.clack.strike(1.0);
            }
            Some(old) if old > gear => {
                self.blip = BLIP_SECONDS * self.rate;
                self.cut = 0.0;
                self.bark = true;
                self.clack.strike(0.7);
                self.knock.strike(0.6);
            }
            _ => {}
        }
    }

    pub fn limit(&mut self, limited: bool) {
        self.limited = limited;
    }

    pub fn tune(&mut self) {
        let (load, revs) = (self.load.value(), self.revs.value() / LIMIT);
        self.muffler.tune(1100.0 + 900.0 * revs + load * (3200.0 + 4200.0 * revs), 0.75);
        self.choke.tune(1300.0 + 1200.0 * revs + load * 12_000.0, 0.7);
        self.breath.tune(1500.0 + 2200.0 * revs, 0.6);
    }

    fn fire(&mut self, load: f32, revs: f32) {
        self.cylinder = (self.cylinder + 1) % CYLINDERS.len();
        let rough = 0.05 + 0.20 * (1.0 - load);
        let strength = CYLINDERS[self.cylinder] * (1.0 + rough * self.noise.next());
        let overrun = smooth(0.35, 0.05, load) * smooth(6500.0, 9500.0, revs);
        let stray = if self.noise.next().abs() < 0.035 * overrun { 1.0 + self.noise.next().abs() } else { 0.0 };
        let returning = self.bark && self.cut <= 0.0;
        if returning {
            self.bark = false;
            self.knock.strike(1.0);
        }
        let last = self.fires[0].age - self.interval;
        self.fires = [Fire { age: last, strength, pop: stray + returning as u8 as f32 * 1.4 }, self.fires[0]];
        let side = if self.cylinder % 2 == 0 { UNEVEN } else { -UNEVEN };
        self.interval = 1.0 + side + JITTER * self.noise.next();
    }

    pub fn next(&mut self, state: &State) -> [f32; 2] {
        self.cut = (self.cut - 1.0).max(0.0);
        self.blip = (self.blip - 1.0).max(0.0);
        let wanted = if self.blip > 0.0 { state.throttle.max(0.75) } else { state.throttle };
        let wanted = if self.limited { wanted.max(STUTTER_LOAD) } else { wanted };
        let stuttering = self.limited && self.beat.turn(STUTTER / self.rate) < STUTTER_CUT;
        let gate = self.gate.to(if self.cut > 0.0 || stuttering { 0.0 } else { 1.0 });
        let load = self.load.to(wanted) * gate;
        let rpm = self.revs.to(state.rpm);
        let revs = rpm / LIMIT;
        let speed = self.speed.to(state.speed);
        let alive = (rpm / 2500.0).min(1.0);

        let pace = rpm / 60.0 * FIRINGS_PER_TURN / self.rate;
        self.fires.iter_mut().for_each(|fire| fire.age += pace);
        if self.fires[0].age >= self.interval {
            self.fire(load, rpm);
        }
        let width = 0.24 - 0.13 * load.sqrt();
        let edge = 1.4 * load * load;
        let gas: f32 = self.fires.iter().map(|fire| {
            fire.strength * (pulse(fire.age, width) + edge * pulse((fire.age - width + CRACK).max(0.0), CRACK)) + fire.pop * pulse(fire.age, 0.08)
        }).sum();
        let raw = self.rumble[0].run(gas).high;
        let mut voiced = raw;
        for (filter, (_, _, gain)) in self.formants.iter_mut().zip(FORMANTS) {
            voiced += filter.run(raw).band * gain * (0.35 + 0.65 * load);
        }
        let drive = 0.7 + 0.6 * load;
        let driven = (voiced * drive).tanh() / drive.sqrt();
        let exhaust = self.rumble[1].run(self.muffler.run(driven).low).high * alive * (0.55 + 0.45 * revs) * (0.40 + 0.60 * load);

        let taped = self.recording.next(rpm / 60.0 * FIRINGS_PER_TURN);
        let taped = taped + BODY * self.body.run(taped).band + AIR * self.air.run(taped).high;
        let taped = self.choke.run(taped).low * alive * (0.55 + 0.45 * revs) * (0.30 + 0.70 * load);
        let share = mix(0.75, 0.30 * (0.5 + 0.5 * load), smooth(4500.0, 8500.0, rpm));
        let exhaust = exhaust * LEVEL * share + taped * RECORDED * (1.0 - share);

        let boost = self.boost.to(load * revs);
        let breath = self.breath.next() * alive * (0.004 + 0.050 * load * revs) * (0.5 + gas * 0.5);
        let vent = self.valve.next() * (boost - load * revs - 0.12).max(0.0) * 0.075;
        let waver = 1.0 + 0.004 * self.flutter.next();
        let whistle = self.whistle.sine((2600.0 + 6200.0 * boost) * waver / self.rate) * boost * boost * 0.012;
        let harvest = smooth(20.0, 50.0, speed) * (1.0 - load);
        let turn = rpm / 60.0 * MOTOR_ORDER / self.rate;
        let motor = (self.motor[0].sine(turn) + 0.4 * self.motor[1].sine(turn * 2.0)) * alive * revs * (0.005 * load + 0.012 * harvest);
        let tooth = speed * 0.45 * FINAL_TEETH / self.rate;
        let mesh = (self.mesh[0].sine(tooth) + 0.5 * self.mesh[1].sine(tooth * 2.0)) * (speed / 60.0).min(1.0) * (0.004 + 0.005 * load);

        let knock = self.knock.next();
        let clack = self.clack.next();
        let thud = self.thud.sine(82.0 / self.rate) * knock * 0.17 + self.dogs.next() * (clack * 0.10 + knock * 0.012);
        let sound = exhaust + breath + vent + whistle + motor + mesh + thud;

        self.echo[self.head] = exhaust * ECHO_LEVEL;
        let sides = ECHOES.map(|delay| sound + self.echo[(self.head + ECHO - delay) % ECHO]);
        self.head = (self.head + 1) % ECHO;
        sides
    }
}
