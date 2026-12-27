use crate::track::{mix, smoothstep, Surface, Track};
use crate::damage::Damage;
use crate::race::TANK;
use crate::setup::Tune;
use crate::soil::Soil;
use crate::tyres::Tyres;
use glam::{EulerRot, Mat3, Mat4, Quat, Vec3};
use std::sync::LazyLock;

pub const TICK: f32 = 1.0 / 240.0;
pub const WHEELBASE: f32 = 3.40;
pub const TRACK_WIDTH: [f32; 2] = [1.62, 1.525];
pub const WHEEL_RADIUS: f32 = 0.355;
pub const FRONT_AXLE_Z: f32 = -WHEELBASE * 0.54;
pub const REAR_AXLE_Z: f32 = WHEELBASE * 0.46;
pub const GEARS: usize = 8;
const MASS: f32 = 780.0;
const LIGHTEST: f32 = 2.0;
const GRAVITY: f32 = 9.81;
const REST_LENGTH: f32 = 0.12;
const TRAVEL: f32 = 0.10;
const STIFFNESS: f32 = 130_000.0;
const BUMP_STOP: f32 = 600_000.0;
const FLOOR: f32 = 0.075;
const PLANK: f32 = 500_000.0;
const RUB: f32 = 0.35;
const CASTER: f32 = 0.008;
const TRAIL: f32 = 0.045;
const DAMPING_COMPRESSION: f32 = 5500.0;
const DAMPING_REBOUND: f32 = 7500.0;
const CONTACT_DEPTH: f32 = REST_LENGTH + WHEEL_RADIUS;
const COM_OFFSET: f32 = 0.28 - CONTACT_DEPTH;
const STATIC_COMPRESSION: f32 = MASS * GRAVITY * 0.25 / STIFFNESS;
const WHEEL_INERTIA: f32 = 0.9 * 12.0 * WHEEL_RADIUS * WHEEL_RADIUS;
const ENGINE_INERTIA: f32 = 0.10;
const TYRE_FRICTION: f32 = 2.36;
const LOAD_SENSITIVITY: f32 = 0.88;
const REFERENCE_LOAD: f32 = 2000.0;
const ROLLING_RESISTANCE: f32 = 0.014;
const IDLE_RPM: f32 = 3500.0;
const REV_LIMIT: f32 = 11_800.0;
const TO_RADIANS: f32 = std::f32::consts::TAU / 60.0;
const CRUISE_SHARE: f32 = 0.84;
pub const MAX_RPM: f32 = 13_000.0;
const FULL_POWER_RPM: f32 = 10_500.0;
const ENGINE_POWER: f32 = 400_000.0;
const MOTOR_POWER: f32 = 350_000.0;
const MOTOR_USUAL: f32 = 250_000.0;
const MOTOR_RPM: f32 = 7000.0;
const BATTERY: f32 = 4_000_000.0;
const BOOST: f32 = 1_000_000.0;
const RESERVE: f32 = 0.35;
const RATIOS: [f32; GEARS] = [3.90, 3.10, 2.60, 2.25, 1.98, 1.76, 1.58, 1.41];
const FINAL_DRIVE: f32 = 3.40;
const EFFICIENCY: f32 = 0.95;
const HARVEST: f32 = 250_000.0;
const SHIFT_UP: f32 = 12_400.0;
const SHIFT_DOWN: f32 = 8200.0;
const SHIFT_TIME: f32 = 0.06;
const CRAWL: f32 = 3.0;
const SHIFT_COOLDOWN: f32 = 0.30;
const MAX_BRAKE: f32 = 15_000.0;
const HOLD_SLIP: f32 = 0.075;
pub const BRAKE_BALANCE: f32 = 0.705;
const DOWNFORCE_AREA: f32 = 4.95;
const DRAG_AREA: f32 = 1.12;
const OPEN_DRAG: f32 = 0.64;
const OPEN_DOWNFORCE: f32 = 0.55;
const TOW_DRAG: f32 = 0.42;
const TOW_DOWNFORCE: f32 = 0.048;
const WING_TIME: f32 = 0.30;
const WING_SPEED: f32 = 45.0;
const STRAIGHT: f32 = 0.0022;
const AIR: f32 = 1.225;
const AERO_BALANCE: f32 = 0.43;
pub const MAX_STEER: f32 = 0.36;
const HIGH_SPEED_STEER: f32 = 0.22;
const STEER_REFERENCE: f32 = 75.0;
const LOW_SPEED: f32 = 2.0;
const TYRE_STIFFNESS: f32 = 300_000.0;
const TYRE_SIDE_STIFFNESS: f32 = 420_000.0;
const MOST_SQUASH: f32 = 0.024;
const MOST_SHEAR: f32 = 0.022;
const MOST_LEAN: f32 = 60.0;
const REACH_UP: f32 = 1.1;
const REACH_ALONG: f32 = 36.0;
const BOUNCE: f32 = 0.15;
const SCRAPE: f32 = 0.25;
const REBOUND: f32 = 1.10;
const GRAZE: f32 = 0.25;
const MOST_TURN: f32 = 6.0;
const MOST_TUMBLE: f32 = 12.0;
const LEDGE: f32 = 0.12;
const CLIMBING: f32 = 3.0;
const LEAP: f32 = 0.5;
const DEEPEST: f32 = 0.15;
const LEVELLING: (f32, f32) = (16.0, 6.0);
const UPRIGHT: f32 = 0.35;
const RESTING: f32 = 0.30;
const HEAVIEST: f32 = 60_000.0;
const REVERSING: f32 = 6.0;
const REVERSE_PUSH: f32 = 3200.0;
const HULL: [(f32, f32); 4] = [(-0.95, -2.75), (0.95, -2.75), (-0.95, 2.35), (0.95, 2.35)];

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Device {
    #[default]
    Keys,
    Stick,
    Wheel,
}

#[derive(Clone, Copy, Default, Debug)]
pub struct Controls {
    pub throttle: f32,
    pub brake: f32,
    pub steer: f32,
    pub device: Device,
    pub boost: bool,
    pub back: bool,
    pub held: f32,
    pub idle: f32,
    pub typed: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Wheel {
    pub steer: f32,
    pub spin: f32,
    pub angle: f32,
    pub compression: f32,
    pub load: f32,
    pub side: f32,
    pub slip_ratio: f32,
    pub slip_angle: f32,
    pub sliding: f32,
    pub grounded: bool,
    pub contact: Vec3,
    pub surface: Surface,
    pub heat: f32,
    pub floor: Option<f32>,
    pub sunk: f32,
}

impl Default for Wheel {
    fn default() -> Self {
        Wheel {
            steer: 0.0,
            spin: 0.0,
            angle: 0.0,
            compression: STATIC_COMPRESSION,
            load: 0.0,
            side: 0.0,
            slip_ratio: 0.0,
            slip_angle: 0.0,
            sliding: 0.0,
            grounded: false,
            contact: Vec3::ZERO,
            surface: Surface::Road,
            heat: 0.0,
            floor: None,
            sunk: 0.0,
        }
    }
}

impl Wheel {
    pub fn brake_heat(&self) -> f32 {
        self.heat
    }

    pub fn squash(&self) -> f32 {
        (self.load / TYRE_STIFFNESS).clamp(0.0, MOST_SQUASH)
    }

    pub fn shear(&self) -> f32 {
        (self.side / TYRE_SIDE_STIFFNESS).clamp(-MOST_SHEAR, MOST_SHEAR)
    }

    pub fn trail(&self) -> f32 {
        CASTER + TRAIL * (1.0 - self.slip_angle.abs() / *PEAK_ANGLE / 1.3).max(0.0)
    }

    pub fn strain(&self) -> f32 {
        (self.slip_ratio / *PEAK_RATIO).hypot(self.slip_angle / *PEAK_ANGLE)
    }
}

#[derive(Clone, Debug)]
pub struct Car {
    pub position: Vec3,
    pub rotation: Quat,
    pub velocity: Vec3,
    pub spin: Vec3,
    pub wheels: [Wheel; 4],
    pub controls: Controls,
    pub gear: usize,
    pub rpm: f32,
    pub acceleration: Vec3,
    pub impact: f32,
    pub scraped: f32,
    pub soil: Soil,
    pub wing: f32,
    pub water: f32,
    pub charge: f32,
    pub tow: f32,
    pub tyres: Tyres,
    pub damage: Damage,
    pub toughness: f32,
    pub boost: f32,
    pub chasing: bool,
    pub tune: Tune,
    pub haste: f32,
    pub aided: bool,
    pub manual: bool,
    pub clutch: f32,
    asked: i32,
    shift_timer: f32,
    cooldown: f32,
    hint: usize,
    beyond: f32,
    spared: f32,
}

fn magic(slip: f32, b: f32, c: f32, e: f32) -> f32 {
    let x = b * slip;
    (c * (x - e * (x - x.atan())).atan()).sin()
}

pub fn longitudinal_grip(slip: f32) -> f32 {
    magic(slip, 12.0, 1.60, 0.60)
}

pub fn lateral_grip(slip: f32) -> f32 {
    magic(slip, 23.0, 1.40, 0.60)
}

static PEAK_RATIO: LazyLock<f32> = LazyLock::new(|| peak(longitudinal_grip));
pub static PEAK_ANGLE: LazyLock<f32> = LazyLock::new(|| peak(lateral_grip));

fn peak(grip: fn(f32) -> f32) -> f32 {
    (1..1000).map(|k| k as f32 * 0.001).max_by(|a, b| grip(*a).total_cmp(&grip(*b))).unwrap()
}

fn engine_torque(rpm: f32) -> f32 {
    if rpm > MAX_RPM {
        return 0.0;
    }
    let low = 0.72 + 0.28 * (rpm / FULL_POWER_RPM).min(1.0);
    ENGINE_POWER * low / (rpm.max(FULL_POWER_RPM) * TO_RADIANS)
}

fn motor_torque(rpm: f32, speed: f32, boosted: bool) -> f32 {
    let kph = speed * 3.6;
    let taper = if boosted { 7100.0 - 20.0 * kph } else { (1800.0 - 5.0 * kph).min(6900.0 - 20.0 * kph) } * 1000.0;
    let most = if boosted { MOTOR_POWER } else { MOTOR_USUAL };
    if rpm > MAX_RPM { 0.0 } else { taper.clamp(0.0, most) / (rpm.max(MOTOR_RPM) * TO_RADIANS) }
}

pub fn cornering(speed: f32, tune: &Tune) -> f32 {
    cornering_over(speed, tune, 0.0)
}

pub fn cornering_over(speed: f32, tune: &Tune, heave: f32) -> f32 {
    let down = 0.5 * AIR * speed * speed * DOWNFORCE_AREA * tune.press(speed);
    let axle = |balance: f32, weight: f32| {
        let load = (MASS * (GRAVITY + heave).max(LIGHTEST) * weight + down * balance) * 0.5;
        2.0 * TYRE_FRICTION * REFERENCE_LOAD * (load / REFERENCE_LOAD).powf(LOAD_SENSITIVITY)
    };
    let front = axle(AERO_BALANCE, 0.46) / 0.46;
    let rear = axle(1.0 - AERO_BALANCE, 0.54) / 0.54;
    front.min(rear) / MASS * tune.hold(speed)
}

pub fn pull(speed: f32, tune: &Tune) -> f32 {
    pull_with(speed, tune, CRUISE_SHARE)
}

pub fn pull_with(speed: f32, tune: &Tune, motor: f32) -> f32 {
    let push = (0..GEARS)
        .map(|gear| {
            let ratio = RATIOS[gear] * FINAL_DRIVE * tune.gearing;
            let rpm = speed / WHEEL_RADIUS * ratio * 60.0 / std::f32::consts::TAU;
            (engine_torque(rpm.max(IDLE_RPM)) + motor_torque(rpm.max(IDLE_RPM), speed, false) * motor) * ratio * EFFICIENCY / WHEEL_RADIUS
        })
        .fold(0.0, f32::max);
    (push * tune.push(speed) - air_drag(speed, tune)) / MASS - ROLLING_RESISTANCE * GRAVITY
}

pub fn stopping(speed: f32, tune: &Tune) -> f32 {
    ((MAX_BRAKE / WHEEL_RADIUS) / MASS).min(cornering(speed, tune) * 0.92) + air_drag(speed, tune) / MASS
}

fn air_drag(speed: f32, tune: &Tune) -> f32 {
    0.5 * AIR * speed * speed * DRAG_AREA * tune.drag * mix(1.0, OPEN_DRAG, smoothstep(55.0, 75.0, speed))
}

pub fn wheel_centre(index: usize) -> Vec3 {
    let mount = wheel_mount(index);
    Vec3::new(mount.x, WHEEL_RADIUS, mount.z)
}

fn wheel_mount(index: usize) -> Vec3 {
    let x = if index % 2 == 0 { -0.5 } else { 0.5 } * TRACK_WIDTH[index / 2];
    let z = if index < 2 { FRONT_AXLE_Z } else { REAR_AXLE_Z };
    Vec3::new(x, 0.0, z)
}

impl Car {
    pub fn on_grid(track: &Track, s: f32, d: f32) -> Car {
        let sample = track.at(s);
        let (index, _) = track.sample_at(s);
        let ground = sample.pos + sample.right * d;
        let level = Quat::from_mat3(&Mat3::from_cols(sample.right, Vec3::Y, -sample.tangent));
        let floor: [Vec3; 4] = std::array::from_fn(|wheel| {
            let under = ground + level * wheel_mount(wheel).with_y(0.0);
            under.with_y(track.ground(under.x, under.z, Some(index)).0)
        });
        let back = (floor[2] + floor[3] - floor[0] - floor[1]).normalize();
        let up = back.cross(floor[1] + floor[3] - floor[0] - floor[2]).normalize();
        let height = floor.iter().map(|spot| spot.y).sum::<f32>() * 0.25;
        let rotation = Quat::from_mat3(&Mat3::from_cols(up.cross(back), up, back));
        let origin = ground.with_y(height) + up * (CONTACT_DEPTH - STATIC_COMPRESSION);
        Car {
            position: origin + up * COM_OFFSET,
            rotation,
            velocity: Vec3::ZERO,
            spin: Vec3::ZERO,
            wheels: [Wheel::default(); 4],
            controls: Controls::default(),
            gear: 0,
            rpm: IDLE_RPM,
            acceleration: Vec3::ZERO,
            impact: 0.0,
            scraped: 0.0,
            soil: Soil::default(),
            wing: 0.0,
            water: 0.0,
            charge: 1.0,
            tow: 0.0,
            tyres: Tyres::default(),
            damage: Damage::default(),
            toughness: 1.0,
            boost: TANK,
            chasing: false,
            tune: Tune::default(),
            haste: 1.0,
            aided: false,
            manual: false,
            clutch: 0.0,
            asked: 0,
            shift_timer: 0.0,
            cooldown: 0.0,
            hint: index,
            beyond: f32::MAX,
            spared: 0.0,
        }
    }

    pub fn roll(&mut self, speed: f32) {
        self.velocity = self.forward() * speed;
        for wheel in &mut self.wheels {
            wheel.spin = speed / WHEEL_RADIUS;
        }
        let rpm = |gear: usize| speed / WHEEL_RADIUS * RATIOS[gear] * FINAL_DRIVE * self.tune.gearing / TO_RADIANS;
        self.gear = (0..GEARS).find(|gear| rpm(*gear) < SHIFT_UP).unwrap_or(GEARS - 1);
    }

    pub fn fit(&mut self, tune: Tune) {
        self.boost *= tune.surge / self.tune.surge;
        self.tune = tune;
    }

    pub fn placed(&self, track: &Track, s: f32, d: f32) -> Car {
        let Car { tyres, damage, soil, boost, chasing, charge, tune, haste, aided, manual, .. } = self.clone();
        Car { tyres, damage, soil, boost, chasing, charge, tune, haste, aided, manual, ..Car::on_grid(track, s, d) }
    }

    pub fn forward(&self) -> Vec3 {
        self.rotation * Vec3::NEG_Z
    }

    pub fn up(&self) -> Vec3 {
        self.rotation * Vec3::Y
    }

    pub fn speed_kph(&self) -> f32 {
        self.velocity.length() * 3.6
    }

    pub fn gear_name(&self) -> String {
        if self.backing() { "R".into() } else { (self.gear + 1).to_string() }
    }

    pub fn backing(&self) -> bool {
        self.controls.back
    }

    pub fn track_index(&self) -> usize {
        self.hint
    }

    fn mount_origin(&self) -> Vec3 {
        self.position - self.up() * COM_OFFSET
    }

    pub fn body_transform(&self) -> Mat4 {
        let origin = self.mount_origin() - self.up() * (CONTACT_DEPTH - STATIC_COMPRESSION);
        Mat4::from_rotation_translation(self.rotation, origin)
    }

    pub fn wheel_transform(&self, index: usize) -> Mat4 {
        let wheel = &self.wheels[index];
        let mount = wheel_mount(index);
        let drop = REST_LENGTH - wheel.compression.min(TRAVEL);
        let camber = if index < 2 { 0.05 } else { 0.025 } * if index % 2 == 0 { -1.0 } else { 1.0 };
        let local = Quat::from_euler(EulerRot::YZX, -wheel.steer, camber, -wheel.angle);
        Mat4::from_translation(self.mount_origin())
            * Mat4::from_quat(self.rotation)
            * Mat4::from_rotation_translation(local, mount - Vec3::Y * drop)
    }

    pub fn step(&mut self, track: &Track) {
        self.shift_timer = (self.shift_timer - TICK).max(0.0);
        self.cooldown = (self.cooldown - TICK).max(0.0);
        self.impact *= 1.0 - 4.0 * TICK;
        let before = self.velocity;
        let mut force = Vec3::NEG_Y * MASS * GRAVITY;
        let mut torque = Vec3::ZERO;

        let speed = self.velocity.length();
        let authority = match self.controls.device {
            Device::Wheel => 1.0,
            _ => steer_lock(speed) / MAX_STEER,
        };
        let angle = self.controls.steer.clamp(-1.0, 1.0) * MAX_STEER * authority;
        let angle = angle + self.damage.pull();
        self.wheels[0].steer = angle;
        self.wheels[1].steer = angle;

        let drive = self.powertrain();
        for index in 0..4 {
            self.simulate_wheel(index, drive, track, &mut force, &mut torque);
        }

        self.rub_floor(&mut force, &mut torque);

        let pressure = 0.5 * AIR * speed;
        self.move_wings(track, speed);
        force -= self.velocity * pressure * DRAG_AREA * self.tune.drag * mix(1.0, OPEN_DRAG, self.wing) * (1.0 - TOW_DRAG * self.tow);
        let down = -self.up() * pressure * speed * DOWNFORCE_AREA * self.tune.press(speed) * mix(1.0, OPEN_DOWNFORCE, self.wing) * (1.0 - TOW_DOWNFORCE * self.tow);
        let origin = self.mount_origin();
        for (z, share) in [(FRONT_AXLE_Z, AERO_BALANCE * self.damage.front()), (REAR_AXLE_Z, 1.0 - AERO_BALANCE)] {
            let arm = origin + self.rotation * Vec3::new(0.0, 0.0, z) - self.position;
            force += down * share;
            torque += arm.cross(down * share);
        }

        self.velocity += force / MASS * TICK;
        let inertia = Vec3::new(
            MASS / 12.0 * (0.25 + 23.04),
            MASS / 12.0 * (1.0 + 23.04),
            MASS / 12.0 * (2.56 + 0.25),
        );
        let local_spin = self.rotation.inverse() * self.spin;
        let local_torque = self.rotation.inverse() * torque - local_spin.cross(inertia * local_spin);
        self.spin = (self.spin + self.rotation * (local_torque / inertia) * TICK).clamp_length_max(MOST_TUMBLE);
        if self.wheels.iter().all(|wheel| wheel.load <= 0.0) {
            let tumbling = self.spin.with_y(0.0);
            self.spin += (self.up().cross(Vec3::Y) * LEVELLING.0 - tumbling * LEVELLING.1) * TICK;
        }
        self.position += self.velocity * TICK;
        self.rotation = (Quat::from_scaled_axis(self.spin * TICK) * self.rotation).normalize();
        self.resolve_barriers(track);
        self.rest_on_the_ground(track);
        self.acceleration = self
            .acceleration
            .lerp((self.velocity - before) / TICK, 1.0 - (-TICK * 12.0f32).exp());
        self.hint = track
            .locate(self.position.x, self.position.z, Some(self.hint))
            .index;
        let loose = self.wheels.iter().filter(|wheel| wheel.grounded && matches!(wheel.surface, Surface::Grass | Surface::Gravel)).count();
        self.soil.gather(self.velocity.length() * TICK, loose as f32 / 4.0);
    }

    fn rub_floor(&mut self, force: &mut Vec3, torque: &mut Vec3) {
        self.scraped = 0.0;
        let (origin, up) = (self.mount_origin(), self.up());
        for (axle, z) in [(0, FRONT_AXLE_Z), (2, REAR_AXLE_Z)] {
            let depth = (self.wheels[axle].compression + self.wheels[axle + 1].compression) * 0.5 - FLOOR;
            if depth <= 0.0 {
                continue;
            }
            let arm = origin + self.rotation * Vec3::new(0.0, -CONTACT_DEPTH, z) - self.position;
            let load = PLANK * depth;
            let slide = self.velocity - up * self.velocity.dot(up);
            let push = up * load - slide.normalize_or_zero() * RUB * load * (slide.length() / LOW_SPEED).min(1.0);
            *force += push;
            *torque += arm.cross(push);
            self.scraped += load / (MASS * GRAVITY);
        }
    }

    fn rest_on_the_ground(&mut self, track: &Track) {
        if self.up().y >= UPRIGHT {
            return;
        }
        let ground = track.ground(self.position.x, self.position.z, Some(self.hint)).0;
        if self.position.y < ground + RESTING {
            self.position.y = ground + RESTING;
            self.velocity.y = self.velocity.y.max(0.0);
            self.velocity *= 1.0 - 3.0 * TICK;
            self.spin *= 1.0 - 3.0 * TICK;
        }
    }

    pub fn lean(&self) -> Vec3 {
        (self.rotation.inverse() * -self.acceleration).clamp_length_max(MOST_LEAN)
    }

    pub fn needs_rescue(&self) -> bool {
        let finite = self.position.is_finite() && self.velocity.is_finite() && self.spin.is_finite() && self.rotation.is_finite();
        !finite || self.up().y < UPRIGHT
    }

    pub fn towards(&self, next: &Car, share: f32) -> Car {
        let mut blend = next.clone();
        blend.position = self.position.lerp(next.position, share);
        blend.rotation = self.rotation.slerp(next.rotation, share);
        blend.velocity = self.velocity.lerp(next.velocity, share);
        for (wheel, (old, new)) in blend.wheels.iter_mut().zip(self.wheels.iter().zip(&next.wheels)) {
            wheel.angle = new.angle - new.spin * TICK * (1.0 - share);
            wheel.compression = old.compression + (new.compression - old.compression) * share;
            wheel.steer = old.steer + (new.steer - old.steer) * share;
        }
        blend
    }

    pub fn shift(&mut self, by: i32) {
        self.asked = (self.asked + by).clamp(-2, 2);
    }

    fn obey(&mut self, turning: f32) {
        if self.shift_timer > 0.0 || self.asked == 0 && (self.gear == 0 || self.velocity.length() > CRAWL) {
            return;
        }
        let next = match self.asked {
            0 => 0,
            asked => (self.gear as i32 + asked.signum()).clamp(0, GEARS as i32 - 1) as usize,
        };
        self.asked -= self.asked.signum();
        let spun = turning * RATIOS[next] * FINAL_DRIVE * self.tune.gearing;
        if next != self.gear && (next > self.gear || spun < MAX_RPM) {
            self.gear = next;
            self.shift_timer = SHIFT_TIME;
        }
    }

    fn powertrain(&mut self) -> f32 {
        if self.controls.back {
            self.gear = 0;
            let retreat = -self.velocity.dot(self.forward());
            self.rpm = IDLE_RPM + (REV_LIMIT - IDLE_RPM) * 0.5 * (retreat / REVERSING).clamp(0.0, 1.0);
            return -REVERSE_PUSH * WHEEL_RADIUS * 0.5 * self.controls.throttle.clamp(0.0, 1.0) * ((REVERSING - retreat) * 0.5).clamp(0.0, 1.0);
        }
        let to_rpm = 60.0 / std::f32::consts::TAU;
        let ratio = RATIOS[self.gear] * FINAL_DRIVE * self.tune.gearing;
        let driven = (self.wheels[2].spin + self.wheels[3].spin) * 0.5;
        let revving = IDLE_RPM + (REV_LIMIT - IDLE_RPM) * self.clutch.clamp(0.0, 1.0);
        self.rpm = (driven.abs() * ratio * to_rpm).max(revving);
        let road = self.velocity.dot(self.forward()).abs() / WHEEL_RADIUS * ratio * to_rpm;
        if self.manual {
            self.obey(road / ratio);
        } else if self.shift_timer <= 0.0 && self.cooldown <= 0.0 {
            let reference = self.rpm.min(road.max(IDLE_RPM));
            let next = if reference >= SHIFT_UP && self.gear + 1 < GEARS {
                self.gear + 1
            } else if reference <= SHIFT_DOWN && self.gear > 0 {
                self.gear - 1
            } else {
                self.gear
            };
            if next != self.gear {
                self.gear = next;
                self.shift_timer = SHIFT_TIME;
                self.cooldown = SHIFT_COOLDOWN;
            }
        }
        let throttle = if self.shift_timer > 0.0 { 0.0 } else { self.controls.throttle.clamp(0.0, 1.0) };
        let speed = self.velocity.length();
        let share = smoothstep(0.0, RESERVE, self.charge);
        let usual = motor_torque(self.rpm, speed, false) * throttle * share;
        let extra = if self.controls.boost && self.boost > 0.0 { (motor_torque(self.rpm, speed, true) - motor_torque(self.rpm, speed, false)) * throttle } else { 0.0 };
        self.boost = (self.boost - extra * self.rpm * TO_RADIANS / BOOST * TICK).max(0.0);
        let motor = usual + extra;
        let spent = usual * self.rpm * TO_RADIANS;
        let regained = self.wheels[2..].iter().map(|w| w.spin.abs()).sum::<f32>() * MAX_BRAKE * (1.0 - BRAKE_BALANCE - self.tune.balance) * 0.5 * self.controls.brake.clamp(0.0, 1.0);
        let coasting = if speed > 12.0 { HARVEST * (1.0 - smoothstep(0.55, 0.95, self.controls.throttle)) } else { 0.0 };
        let gained = regained.min(MOTOR_POWER).max(coasting) * self.tune.recovery;
        self.charge = (self.charge + (gained - spent) / BATTERY * TICK).clamp(0.0, 1.0);
        let slip = self.wheels[2].slip_ratio.max(self.wheels[3].slip_ratio);
        let held = if self.aided || self.controls.device == Device::Keys { 1.0 - smoothstep(HOLD_SLIP * 0.7, HOLD_SLIP * 1.6, slip) } else { 1.0 };
        (engine_torque(self.rpm) * throttle + motor) * held * ratio * EFFICIENCY * self.tune.push(speed) * 0.5
    }

    fn move_wings(&mut self, track: &Track, speed: f32) {
        let open = self.controls.throttle > 0.9
            && self.controls.brake < 0.02
            && speed > WING_SPEED
            && (0..5).all(|k| {
                let ahead = (speed * 0.15 * k as f32 / track.step) as usize;
                track.samples[(self.hint + ahead) % track.samples.len()].curvature.abs() < STRAIGHT
            });
        let step = TICK / WING_TIME;
        self.wing = if open { (self.wing + step).min(1.0) } else { (self.wing - step * 2.0).max(0.0) };
    }

    fn simulate_wheel(&mut self, index: usize, drive: f32, track: &Track, force: &mut Vec3, torque: &mut Vec3) {
        let front = index < 2;
        let up = self.up();
        let mount = self.mount_origin() + self.rotation * wheel_mount(index);
        let (height, normal, surface, located) = track.ground(mount.x, mount.z, Some(self.hint));
        let moved = self.velocity.with_y(0.0).length() * TICK;
        let wheel = &mut self.wheels[index];
        let rise = height - wheel.floor.replace(height).unwrap_or(height);
        let sudden = if rise.abs() > LEDGE + moved { rise } else { 0.0 };
        wheel.sunk = (wheel.sunk + sudden - (wheel.sunk * 4.0).min(CLIMBING) * TICK).max(0.0);
        let height = height - wheel.sunk + track.bump(&located, surface);
        let distance = (mount.y - height) * normal.y / up.dot(normal).max(0.2);
        let bias = BRAKE_BALANCE + self.tune.balance;
        let share = if front { bias } else { 1.0 - bias };
        let eased = match self.controls.device {
            _ if self.controls.typed => 1.0 - smoothstep(HOLD_SLIP * 0.25, HOLD_SLIP * 0.7, -self.wheels[index].slip_ratio),
            device if self.aided || device == Device::Keys => 1.0 - smoothstep(HOLD_SLIP * 0.7, HOLD_SLIP * 1.6, -self.wheels[index].slip_ratio),
            _ => 1.0,
        };
        let brake = MAX_BRAKE * share * 0.5 * self.controls.brake.clamp(0.0, 1.0) * eased;
        let ratio = RATIOS[self.gear] * FINAL_DRIVE * self.tune.gearing;
        let inertia = if front {
            WHEEL_INERTIA
        } else {
            WHEEL_INERTIA + ENGINE_INERTIA * ratio * ratio * 0.5
        };
        let drive = if front { 0.0 } else { drive };
        let (velocity, spin, position) = (self.velocity, self.spin, self.position);
        let forward_axis = self.forward();
        let wheel = &mut self.wheels[index];
        let heating = brake * wheel.spin.abs() * 6e-6;
        wheel.heat = (wheel.heat + (heating - wheel.heat * 0.9) * TICK).clamp(0.0, 1.0);
        wheel.angle = (wheel.angle + wheel.spin * TICK).rem_euclid(std::f32::consts::TAU);
        wheel.surface = surface;

        if distance > CONTACT_DEPTH || up.dot(normal) < UPRIGHT {
            wheel.grounded = false;
            wheel.compression = (wheel.compression - TICK * 2.0).max(0.0);
            wheel.load = 0.0;
            wheel.side = 0.0;
            wheel.sliding = 0.0;
            integrate_spin(wheel, drive, brake, 0.0, inertia, 0.0);
            return;
        }
        wheel.grounded = true;
        let contact = mount - up * distance;
        wheel.contact = contact;
        let squash = CONTACT_DEPTH - distance;
        wheel.compression = squash;
        let arm = contact - position;
        let at_contact = velocity + spin.cross(arm);
        let axis_speed = at_contact.dot(up);
        let damping = if axis_speed < 0.0 { DAMPING_COMPRESSION } else { DAMPING_REBOUND } * self.tune.springs;
        let spring = STIFFNESS * squash + BUMP_STOP * (squash - TRAVEL).max(0.0);
        let spring = spring + STIFFNESS * (self.tune.springs - 1.0) * (squash - STATIC_COMPRESSION);
        let load = (spring - damping * axis_speed).clamp(0.0, HEAVIEST);
        wheel.load = load;

        let heading = Quat::from_axis_angle(up, -wheel.steer) * forward_axis;
        let along = (heading - normal * heading.dot(normal)).normalize();
        let across = along.cross(normal).normalize();
        let forward_speed = at_contact.dot(along);
        let side_speed = at_contact.dot(across);
        let reference = forward_speed.abs().max(LOW_SPEED);
        let slip_speed = wheel.spin * WHEEL_RADIUS - forward_speed;
        wheel.slip_ratio = slip_speed / reference;
        wheel.slip_angle = (-side_speed).atan2(reference);
        let mut demand = glam::Vec2::new(longitudinal_grip(wheel.slip_ratio), lateral_grip(wheel.slip_angle));
        if demand.length() > 1.0 {
            demand = demand.normalize();
        }
        let feel = if surface == Surface::Kerb { self.tune.kerbs } else { 1.0 } * self.tune.hold(velocity.length()) * self.tune.clear(track.rough, self.water);
        let friction = TYRE_FRICTION * surface.grip() * surface.slippery(self.water) * feel * self.tyres.grip(index) * self.damage.hold();
        let limit = friction * REFERENCE_LOAD * (load / REFERENCE_LOAD).powf(LOAD_SENSITIVITY);
        let arrest = MASS * 0.25 * 0.5 * side_speed.abs() / TICK;
        let lateral = (demand.y * limit).clamp(-arrest, arrest);
        let stale = demand.x * limit;
        let stiffness = if slip_speed.abs() < 0.001 { 0.0 } else { (stale / slip_speed).max(0.0) };
        let rolling = ROLLING_RESISTANCE * load * WHEEL_RADIUS;
        integrate_spin(wheel, drive, brake + rolling, stale, inertia, stiffness);
        let available = limit * (1.0 - demand.y * demand.y).max(0.0).sqrt();
        let settled = wheel.spin * WHEEL_RADIUS - forward_speed;
        let longitudinal = if slip_speed.abs() < 0.001 {
            stale.clamp(-available, available)
        } else {
            (stale * settled / slip_speed).clamp(-available, available)
        };
        wheel.side = lateral;
        wheel.sliding = (settled * settled + side_speed * side_speed).sqrt() * (load / REFERENCE_LOAD).min(2.0);
        let rubbed = longitudinal.abs() * settled.abs() + lateral.abs() * side_speed.abs();
        let strain = wheel.strain();
        (self.tyres.care, self.tyres.flex) = (self.tune.wear * self.haste, self.tune.flex);
        self.tyres.work(index, load, forward_speed.abs(), rubbed, strain, self.water);
        let plough = -along * surface.drag() * load * (forward_speed / 5.0).clamp(-1.0, 1.0);
        let total = up * load + along * longitudinal + across * lateral + plough;
        *force += total;
        *torque += arm.cross(total);
    }

    fn resolve_barriers(&mut self, track: &Track) {
        let centre = track.locate(self.position.x, self.position.z, Some(self.hint)).d;
        let (mut deepest, mut facing, mut touched, mut share) = (0.0f32, Vec3::ZERO, Vec3::ZERO, 0.0f32);
        let mut heading = Vec3::ZERO;
        let mut beyond = 0.0f32;
        let mut found = [None; HULL.len()];
        for ((x, z), found) in HULL.into_iter().zip(&mut found) {
            let local = Vec3::new(x, 0.0, z);
            let point = self.position + self.rotation * local;
            let located = track.locate(point.x, point.z, Some(self.hint));
            let sample = track.interpolated(located.index, located.blend);
            let (low, high) = track.bounds_from(&sample, located.s, centre);
            let side = (located.d > (low + high) * 0.5) as usize;
            let (inside, inward) = if side == 1 { (located.d - high, -sample.right) } else { (low - located.d, sample.right) };
            if inside <= 0.0 {
                continue;
            }
            beyond = beyond.max(inside);
            *found = Some((local, located, sample, [low, high], side, inside, inward));
        }
        let expected = self.beyond + self.velocity.length() * TICK + LEAP;
        self.spared = if beyond > expected { beyond } else { self.spared.min(beyond) };
        self.beyond = beyond;
        for (local, located, sample, [low, high], side, inside, inward) in found.into_iter().flatten() {
            let inside = inside - self.spared;
            if inside <= 0.0 {
                continue;
            }
            let edge = if side == 1 { high } else { -low };
            let slope = if edge == sample.barrier[side] { track.closing(located.index, side) } else { 0.0 };
            let across = inward - sample.tangent * slope;
            let steep = across.length();
            let (depth, normal) = (inside / steep, across / steep);
            deepest = deepest.max(depth);
            facing += normal * depth;
            touched += local * depth;
            share += depth;
            heading = sample.tangent;
        }
        let normal = facing.with_y(0.0).normalize_or_zero();
        if share <= 0.0 || normal == Vec3::ZERO {
            return;
        }
        let local = touched / share;
        let arm = self.rotation * local;
        self.position += normal * deepest.min(DEEPEST);
        let closing = -(self.velocity + self.spin.cross(arm)).dot(normal);
        if closing <= 0.0 {
            return;
        }
        let yaw_inertia = MASS / 12.0 * 24.04;
        let lever = arm.cross(normal).y;
        let push = closing * REBOUND / (1.0 / MASS + lever * lever / yaw_inertia);
        let along = (heading - normal * heading.dot(normal)) * self.velocity.dot(heading).signum();
        let impulse = normal * push - along * push * GRAZE;
        let floor = track.ground(self.position.x, self.position.z, Some(self.hint)).1;
        self.velocity += impulse / MASS;
        self.velocity.y -= impulse.dot(floor) / (MASS * floor.y);
        self.spin.y = (self.spin.y + arm.cross(impulse).y / yaw_inertia).clamp(-MOST_TURN, MOST_TURN);
        self.impact = self.impact.max(closing);
        self.damage.hit(local.x, local.z, closing / self.toughness);
    }

    pub fn pace(&self) -> f32 {
        self.tyres.overall() * self.damage.pace()
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Overlap {
    pub depth: f32,
    pub normal: Vec3,
    pub point: Vec3,
}

pub fn overlap(a: &Car, b: &Car) -> Option<Overlap> {
    let between = b.position - a.position;
    if between.y.abs() > REACH_UP || between.length_squared() > REACH_ALONG {
        return None;
    }
    let flat = |v: Vec3| Vec3::new(v.x, 0.0, v.z).normalize_or_zero();
    let corners = |car: &Car| HULL.map(|(x, z)| car.position + car.rotation * Vec3::new(x, 0.0, z));
    let (first, second) = (corners(a), corners(b));
    let span = |points: &[Vec3; 4], axis: Vec3| {
        points.iter().fold((f32::MAX, f32::MIN), |(low, high), p| (low.min(p.dot(axis)), high.max(p.dot(axis))))
    };
    let axes = [a.rotation * Vec3::X, a.forward(), b.rotation * Vec3::X, b.forward()].map(flat);
    let mut found: Option<(f32, Vec3)> = None;
    for axis in axes {
        let ((a_low, a_high), (b_low, b_high)) = (span(&first, axis), span(&second, axis));
        let (after, before) = (a_high - b_low, b_high - a_low);
        let depth = after.min(before);
        if depth <= 0.0 {
            return None;
        }
        if found.is_none_or(|(least, _)| depth < least) {
            found = Some((depth, if after < before { axis } else { -axis }));
        }
    }
    let (depth, normal) = found?;
    let inside = |car: &Car, p: Vec3| {
        let local = car.rotation.inverse() * (p - car.position);
        local.x.abs() < HULL[1].0 + 0.02 && local.z > HULL[0].1 - 0.02 && local.z < HULL[2].1 + 0.02
    };
    let held: Vec<Vec3> = first
        .iter()
        .filter(|p| inside(b, **p))
        .chain(second.iter().filter(|p| inside(a, **p)))
        .copied()
        .collect();
    let point = if held.is_empty() { (a.position + b.position) * 0.5 } else { held.iter().sum::<Vec3>() / held.len() as f32 };
    Some(Overlap { depth, normal, point })
}

pub fn collide(a: &mut Car, b: &mut Car) -> f32 {
    let Some(hit) = overlap(a, b) else { return 0.0 };
    let normal = hit.normal;
    a.position -= normal * hit.depth * 0.5;
    b.position += normal * hit.depth * 0.5;
    let (arm_a, arm_b) = (hit.point - a.position, hit.point - b.position);
    let between = (a.velocity + a.spin.cross(arm_a)) - (b.velocity + b.spin.cross(arm_b));
    let closing = between.dot(normal);
    if closing <= 0.0 {
        return 0.0;
    }
    let yaw_inertia = MASS / 12.0 * 24.04;
    let share = |axis: Vec3| {
        let turn = |arm: Vec3| arm.cross(axis).y.powi(2) / yaw_inertia;
        1.0 / (2.0 / MASS + turn(arm_a) + turn(arm_b))
    };
    let push = closing * (1.0 + BOUNCE) * share(normal);
    let mut slide = between - normal * closing;
    slide.y = 0.0;
    let along = slide.normalize_or_zero();
    let rub = (slide.length() * share(along)).min(push * SCRAPE);
    let impulse = normal * push + along * rub;
    a.velocity -= impulse / MASS;
    b.velocity += impulse / MASS;
    a.spin.y -= arm_a.cross(impulse).y / yaw_inertia;
    b.spin.y += arm_b.cross(impulse).y / yaw_inertia;
    for car in [&mut *a, &mut *b] {
        let local = car.rotation.inverse() * (hit.point - car.position);
        car.damage.hit(local.x, local.z, closing / car.toughness);
    }
    a.impact = a.impact.max(closing);
    b.impact = b.impact.max(closing);
    closing
}

pub fn useful_steer(car: &Car) -> (f32, f32) {
    let (forward, right) = (car.forward(), car.rotation * Vec3::X);
    let along = car.velocity.dot(forward).max(1.0);
    let across = car.velocity.dot(right) - car.spin.y * FRONT_AXLE_Z.abs();
    let straight = (across / along).atan();
    let lock = steer_lock(car.velocity.length());
    ((straight - *PEAK_ANGLE) / lock, (straight + *PEAK_ANGLE) / lock)
}

pub fn steer_lock(speed: f32) -> f32 {
    MAX_STEER * (1.0 + (HIGH_SPEED_STEER - 1.0) * (speed / STEER_REFERENCE).min(1.0))
}

fn integrate_spin(wheel: &mut Wheel, drive: f32, braking: f32, tyre: f32, inertia: f32, stiffness: f32) {
    let resisted = inertia + stiffness * WHEEL_RADIUS * WHEEL_RADIUS * TICK;
    wheel.spin += (drive - tyre * WHEEL_RADIUS) / resisted * TICK;
    let stop = braking / resisted * TICK;
    if wheel.spin.abs() <= stop {
        wheel.spin = 0.0;
    } else {
        wheel.spin -= wheel.spin.signum() * stop;
    }
}
