#![allow(dead_code)]

use apex::crowd::{shapes, Crowd, View, LEVELS};
use apex::people::{clips_for, table, Cast, Figure, Person, FRAMES, SLOTS};
use apex::wear;
use glam::{Mat3, Vec3, Vec4};
use std::sync::OnceLock;

pub fn cast() -> &'static Cast {
    static CAST: OnceLock<Cast> = OnceLock::new();
    CAST.get_or_init(|| Cast::load().unwrap())
}

fn wide(half: u16) -> f32 {
    let (sign, exponent, rest) = (half >> 15, (half >> 10 & 31) as i32, (half & 1023) as f32 / 1024.0);
    let size = if exponent == 0 { rest * 2f32.powi(-14) } else { (1.0 + rest) * 2f32.powi(exponent - 15) };
    if sign == 1 { -size } else { size }
}

pub fn posed(figure: &Figure, level: usize, clip: usize, frame: usize) -> Vec<Vec3> {
    let at = (clip * FRAMES + frame) * SLOTS * 12;
    let row = |slot: usize, k: usize| Vec4::from_array([0, 1, 2, 3].map(|c| wide(figure.moves[at + slot * 12 + k * 4 + c])));
    let turns: Vec<[Vec4; 3]> = (0..SLOTS).map(|slot| [0, 1, 2].map(|k| row(slot, k))).collect();
    figure.levels[level]
        .vertices
        .iter()
        .map(|v| {
            let p = Vec3::from(v.pos).extend(1.0);
            (0..4).map(|k| Vec3::from_array(turns[v.bones[k] as usize].map(|r| r.dot(p))) * v.share[k] as f32 / 255.0).sum()
        })
        .collect()
}

pub fn stood(person: &Person, level: usize, frame: usize) -> Vec<Vec3> {
    let dress = &table().figures[person.figure()];
    let clip = clips_for(dress).position(|clip| clip.name == person.clip().name).unwrap();
    let turn = Mat3::from_rotation_y(-person.place[3]);
    posed(&cast().figures[person.figure()], level, clip, frame).into_iter().map(|p| person.spot() + turn * p).collect()
}

pub fn crowd_faces(crowd: &Crowd, eye: Vec3) -> (usize, usize) {
    static FACES: OnceLock<Vec<usize>> = OnceLock::new();
    let each = FACES.get_or_init(|| {
        let extras = wear::shapes();
        let all: Vec<usize> = cast().figures.iter().flat_map(|figure| &figure.levels).chain(&extras).map(|shape| shape.indices.len() / 3).collect();
        assert_eq!(all.len(), shapes());
        all
    });
    let order = crowd.order(&View { eye, matrix: None, zoom: 1.0, finest: 0, reach: f32::MAX, sparse: f32::MAX }, &[]);
    let people = order.runs.iter().filter(|(shape, _)| *shape < cast().figures.len() * LEVELS).map(|(_, range)| range.len()).sum();
    (people, order.runs.iter().map(|(shape, range)| each[*shape] * range.len()).sum())
}
