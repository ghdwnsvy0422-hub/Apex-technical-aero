use crate::coat::Coat;
use crate::assets;
use crate::mesh::{fingerprint, Frame, Mesh};
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec2, Vec3, Vec4};
use std::sync::OnceLock;

pub const FRAMES: usize = 32;
pub const SLOTS: usize = 32;
pub const HAT: usize = 28;
pub const GRIPS: [usize; 2] = [29, 30];
pub const SHEET: (u32, u32) = (1536, 1024);
pub const SHEET_LEVELS: u32 = 9;
const KEPT: &str = "people_";
const FOLDER: &str = "people";
pub const FILE: &str = "people/people.bin";
const LOOKED_AT: usize = 90;
const APART: f32 = 2.6;
const LOCALS: f32 = 0.27;
const GULF: [&str; 4] = ["bahrain", "jeddah", "lusail", "yas_marina"];

#[derive(serde::Deserialize)]
pub struct Dress {
    pub name: String,
    pub kind: String,
}

#[derive(serde::Deserialize)]
pub struct Clip {
    pub name: String,
    pub seconds: f32,
    #[serde(rename = "for")]
    pub worn_by: Vec<String>,
    #[serde(default)]
    pub seat: bool,
}

#[derive(serde::Deserialize)]
pub struct Table {
    pub levels: Vec<Option<u32>>,
    pub reach: Vec<f32>,
    pub figures: Vec<Dress>,
    pub clips: Vec<Clip>,
}

pub fn table() -> &'static Table {
    static TABLE: OnceLock<Table> = OnceLock::new();
    TABLE.get_or_init(|| serde_json::from_str(include_str!("../data/people.json")).expect("people.json"))
}

pub fn clips_for(dress: &Dress) -> impl Iterator<Item = &'static Clip> + '_ {
    table().clips.iter().filter(|clip| clip.worn_by.contains(&dress.kind))
}

fn rows() -> &'static [usize] {
    static ROWS: OnceLock<Vec<usize>> = OnceLock::new();
    ROWS.get_or_init(|| {
        let counts = table().figures.iter().map(|dress| clips_for(dress).count());
        counts.scan(0, |next, count| Some(std::mem::replace(next, *next + count))).collect()
    })
}

pub fn count_of_rows() -> usize {
    rows().last().copied().unwrap_or(0) + table().figures.last().map_or(0, |dress| clips_for(dress).count())
}

fn wearing(kind: &str) -> Vec<usize> {
    table().figures.iter().enumerate().filter(|(_, dress)| dress.kind == kind).map(|(k, _)| k).collect()
}

#[repr(C)]
#[derive(Clone, Copy, Default, Pod, Zeroable, Debug)]
pub struct Skinned {
    pub pos: [f32; 3],
    pub normal: [i8; 4],
    pub tangent: [i8; 4],
    pub uv: [u16; 2],
    pub bones: [u8; 4],
    pub share: [u8; 4],
}

#[derive(Default)]
pub struct Shape {
    pub vertices: Vec<Skinned>,
    pub indices: Vec<u16>,
}

pub struct Figure {
    pub levels: Vec<Shape>,
    pub moves: Vec<u16>,
}

pub struct Cast {
    pub stamp: u64,
    pub figures: Vec<Figure>,
}

impl Cast {
    pub fn load() -> Result<Cast, String> {
        let path = assets::folder().join(FILE);
        let data = crate::host::fs::read(&path).map_err(|error| format!("{}: {error} (run tools/bake_people.py)", path.display()))?;
        let broken = || format!("{} is damaged", path.display());
        let mut rest = &data[..];
        let mut take = |bytes: usize| -> Result<&[u8], String> {
            let (head, tail) = rest.split_at_checked(bytes).ok_or_else(broken)?;
            rest = tail;
            Ok(head)
        };
        let stamp = u64::from_le_bytes(take(8)?.try_into().unwrap());
        let number = |bytes: &[u8]| u32::from_le_bytes(bytes.try_into().unwrap()) as usize;
        let figures = table()
            .figures
            .iter()
            .map(|dress| {
                take(20)?;
                let levels = (0..table().levels.len())
                    .map(|_| {
                        let (vertices, indices) = (number(take(4)?), number(take(4)?));
                        Ok(Shape { vertices: bytemuck::pod_collect_to_vec(take(vertices * std::mem::size_of::<Skinned>())?), indices: bytemuck::pod_collect_to_vec(take(indices * 2)?) })
                    })
                    .collect::<Result<Vec<_>, String>>()?;
                let moves = bytemuck::pod_collect_to_vec(take(clips_for(dress).count() * FRAMES * SLOTS * 24)?);
                Ok(Figure { levels, moves })
            })
            .collect::<Result<Vec<_>, String>>()?;
        if rest.is_empty() { Ok(Cast { stamp, figures }) } else { Err(broken()) }
    }
}

pub fn stamp() -> Result<u64, String> {
    let path = assets::folder().join(FILE);
    let mut bytes = [0; 8];
    crate::host::fs::File::open(&path).and_then(|mut file| std::io::Read::read_exact(&mut file, &mut bytes)).map_err(|error| format!("{}: {error}", path.display()))?;
    Ok(u64::from_le_bytes(bytes))
}

extern "C" {
    fn apex_clothes_size(width: u32, height: u32, levels: u32, packed: u32) -> u64;
    fn apex_clothes(colour: *const u8, normal: *const u8, width: u32, height: u32, levels: u32, packed: u32, colour_out: *mut u8, normal_out: *mut u8);
}

pub fn clothes_name(stamp: u64, packed: bool) -> String {
    format!("cache/{KEPT}{stamp:016x}_{}.bin", if packed { "packed" } else { "plain" })
}

pub fn dress_sheets(number: usize, packed: bool) -> Result<Vec<u8>, String> {
    let part = |name: &str| assets::open(&format!("{FOLDER}/{number:02}_{name}"));
    let (mut colour, mut relief, cut) = (part("colour.jpg")?.to_rgba8(), part("relief.jpg")?.to_rgba8(), part("cut.png")?.to_luma8());
    let (corner, below) = (SHEET.0 - cut.width(), SHEET.1 - cut.height());
    for (x, y, texel) in colour.enumerate_pixels_mut() {
        let bump = relief.get_pixel_mut(x, y);
        texel[3] = if x >= corner && y >= below { cut.get_pixel(x - corner, y - below)[0] } else { bump[2] };
    }
    let bytes = unsafe { apex_clothes_size(SHEET.0, SHEET.1, SHEET_LEVELS, packed as u32) } as usize;
    let mut made = vec![0u8; bytes * 2];
    let (first, second) = made.split_at_mut(bytes);
    unsafe { apex_clothes(colour.as_ptr(), relief.as_ptr(), SHEET.0, SHEET.1, SHEET_LEVELS, packed as u32, first.as_mut_ptr(), second.as_mut_ptr()) };
    Ok(made)
}

pub fn clothes(stamp: u64, coat: Coat) -> Result<Vec<u8>, String> {
    if coat == Coat::Phone {
        return coat.kept("people");
    }
    let packed = coat.packed();
    let count = table().figures.len();
    let each = unsafe { apex_clothes_size(SHEET.0, SHEET.1, SHEET_LEVELS, packed as u32) } as usize * 2;
    let kept = assets::folder().join(clothes_name(stamp, packed));
    if let Some(all) = crate::host::fs::read(&kept).ok().filter(|all| all.len() == each * count) {
        return Ok(all);
    }
    let workers = crate::host::thread::available_parallelism().map_or(4, |n| n.get());
    let numbers: Vec<usize> = (0..count).collect();
    let mut all = vec![0u8; each * count];
    for (group, room) in numbers.chunks(workers).zip(all.chunks_mut(each * workers)) {
        crate::host::thread::scope(|scope| {
            let jobs: Vec<_> = group.iter().zip(room.chunks_mut(each)).map(|(number, room)| scope.spawn(move || dress_sheets(*number, packed).map(|made| room.copy_from_slice(&made)))).collect();
            jobs.into_iter().try_for_each(|job| job.join().unwrap())
        })?;
    }
    let folder = kept.parent().unwrap();
    for old in crate::host::fs::read_dir(folder).into_iter().flatten().flatten().filter(|entry| entry.file_name().to_string_lossy().starts_with(KEPT)) {
        let _ = crate::host::fs::remove_file(old.path());
    }
    if let Err(error) = crate::host::fs::create_dir_all(folder).and_then(|_| crate::host::fs::write(&kept, &all)) {
        eprintln!("{}: {error}", kept.display());
    }
    Ok(all)
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Head {
    Bare,
    Cap,
    Headset,
    Helmet,
}

const HEADS: [Head; 4] = [Head::Bare, Head::Cap, Head::Headset, Head::Helmet];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Held {
    Nothing,
    Phone,
    Cup,
    Flag,
}

const HANDFULS: [Held; 4] = [Held::Nothing, Held::Phone, Held::Cup, Held::Flag];

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Who {
    pub tone: f32,
    pub shade: f32,
    pub crew: Option<f32>,
    pub head: Head,
}

impl Who {
    pub fn public(tone: f32, shade: f32) -> Who {
        Who { tone, shade, crew: None, head: if tone > 0.64 { Head::Cap } else { Head::Bare } }
    }

    pub fn crew(tone: f32, team: f32) -> Who {
        Who { tone, shade: (tone * 23.7).fract(), crew: Some(team), head: if tone < 0.7 { Head::Headset } else { Head::Cap } }
    }

    pub fn dressed(uv: Vec2) -> Who {
        if uv.x >= 6.0 { Who::crew((uv.x - 6.0) / 0.9, uv.y) } else { Who::public(uv.x, uv.y) }
    }
}

fn hash(a: f32, b: f32, salt: f32) -> f32 {
    let bits = fingerprint(bytemuck::cast_slice(&[a, b, salt]));
    ((bits ^ (bits >> 29)).wrapping_mul(0xbf58_476d_1ce4_e5b9) >> 40) as f32 / (1u64 << 24) as f32
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Pose {
    clip: &'static str,
    phase: f32,
}

impl Pose {
    fn of(clips: &[&'static str], pick: f32) -> Pose {
        let at = pick.rem_euclid(1.0) * clips.len() as f32;
        Pose { clip: clips[(at as usize).min(clips.len() - 1)], phase: hash(pick, 0.0, 3.0) }
    }

    pub fn standing(pick: f32) -> Pose {
        Pose::of(&["stand", "wait", "talk", "stand", "text", "photo", "look", "wait", "drink", "clap", "talk", "cheer"], pick)
    }

    pub fn working(pick: f32) -> Pose {
        Pose::of(&["stand", "wait", "stand", "wait"], pick)
    }

    pub fn busy(pick: f32) -> Pose {
        Pose::of(&["bench", "reach", "notes", "bench", "listen"], pick)
    }

    pub fn crouching() -> Pose {
        Pose { clip: "crouch_work", phase: 0.0 }
    }

    pub fn holding(height: f32) -> Pose {
        Pose { clip: if height > 1.12 { "reach" } else { "bench" }, phase: height.fract() }
    }

    pub fn seated() -> Pose {
        Pose { clip: "sit", phase: 0.0 }
    }

    pub fn watching(pick: f32) -> Pose {
        Pose::of(&["sit", "sit_lean", "sit", "sit_look", "sit_lean", "sit_cheer", "sit", "sit_think", "sit_photo", "sit_lean", "sit_clap", "sit", "sit_text", "sit_cheer", "sit_drink", "sit_look"], pick)
    }

    pub fn driving_desk() -> Pose {
        Pose { clip: "desk", phase: 0.0 }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Default, Pod, Zeroable, Debug)]
pub struct Person {
    pub place: [f32; 4],
    pub act: [f32; 4],
    pub look: [f32; 4],
}

const DARKEST: usize = 15;

impl Person {
    pub fn new(frame: Frame, who: &Who, pose: &Pose) -> Person {
        let chance = |salt: f32| hash(who.tone, who.shade, salt);
        let kind = match (who.crew, who.head) {
            (None, _) => "public",
            (_, Head::Helmet) => "suit",
            _ => "crew",
        };
        let choices = wearing(kind);
        let figure = choices[((chance(1.0) * choices.len() as f32) as usize).min(choices.len() - 1)];
        let held = match pose.clip {
            "photo" | "sit_photo" | "text" | "sit_text" => Held::Phone,
            "drink" | "sit_drink" => Held::Cup,
            "sit_cheer" if chance(5.0) < 0.35 => Held::Flag,
            _ => Held::Nothing,
        };
        let mut person = Person {
            place: frame.origin.extend(frame.right.z.atan2(frame.right.x)).into(),
            act: [0.0, (pose.phase + chance(2.0)).fract(), figure as f32, 0.0],
            look: [who.tone, who.shade, who.crew.unwrap_or(-1.0), (HEADS.iter().position(|head| *head == who.head).unwrap() + 4 * held as usize) as f32],
        };
        person.perform(figure, pose.clip);
        person
    }

    pub fn led(frame: Frame, who: &Who, number: usize) -> Person {
        let person = Person::new(frame, who, &Pose::crouching());
        Person { act: [(count_of_rows() + number / FRAMES) as f32, (number % FRAMES) as f32 / FRAMES as f32, person.act[2], 0.0], ..person }
    }

    pub fn driver(frame: Frame, team: usize, face: usize, number: usize) -> Person {
        let suits = wearing("suit");
        let mut person = Person::led(frame, &Who { head: Head::Helmet, ..Who::crew(0.4, team as f32) }, number);
        person.act[2] = suits[if face == DARKEST { 1 } else { 2 }.min(suits.len() - 1)] as f32;
        person.look[1] = face as f32 + 0.5;
        person.look[3] = (HEADS.iter().position(|head| *head == Head::Cap).unwrap() + 16) as f32;
        person
    }

    pub fn stance(&self) -> Mat4 {
        let (sin, cos) = self.place[3].sin_cos();
        Mat4::from_cols(Vec4::new(cos, 0.0, sin, 0.0), Vec4::Y, Vec4::new(-sin, 0.0, cos, 0.0), self.spot().extend(1.0))
    }

    fn perform(&mut self, figure: usize, name: &str) {
        let find = |name: &str| clips_for(&table().figures[figure]).enumerate().find(|(_, clip)| clip.name == name).map(|(k, clip)| (k, clip.seconds));
        let (k, seconds) = find(name).or_else(|| find("stand")).expect("everyone can stand");
        self.act = [(rows()[figure] + k) as f32, self.act[1], figure as f32, 1.0 / seconds];
    }

    pub fn moved(self, by: Vec3) -> Person {
        let [x, y, z, turn] = self.place;
        Person { place: (Vec3::new(x, y, z) + by).extend(turn).into(), ..self }
    }

    pub fn spot(&self) -> Vec3 {
        Vec3::from_slice(&self.place)
    }

    pub fn figure(&self) -> usize {
        self.act[2] as usize
    }

    pub fn clip(&self) -> &'static Clip {
        let figure = self.figure();
        clips_for(&table().figures[figure]).nth(self.act[0] as usize - rows()[figure]).unwrap()
    }

    pub fn team(&self) -> Option<f32> {
        (self.look[2] >= 0.0).then_some(self.look[2])
    }

    pub fn head(&self) -> Head {
        HEADS[self.look[3] as usize % 4]
    }

    pub fn held(&self) -> Held {
        HANDFULS[self.look[3] as usize / 4 % 4]
    }
}

pub fn settle(people: &mut Vec<Person>, mut person: Person) {
    let beside: Vec<usize> = people.iter().rev().take(LOOKED_AT).filter(|other| other.spot().distance(person.spot()) < APART).map(Person::figure).collect();
    let choices = wearing(&table().figures[person.figure()].kind);
    let own = choices.iter().position(|k| *k == person.figure()).unwrap_or(0);
    let free = (0..choices.len()).map(|step| choices[(own + step * 7) % choices.len()]).find(|k| !beside.contains(k));
    if let Some(figure) = free.filter(|figure| *figure != person.figure()) {
        person.perform(figure, &person.clip().name);
    }
    people.push(person);
}

pub fn dress_locally(people: &mut [Person], track: &str) {
    if !GULF.contains(&track) {
        return;
    }
    let local = wearing("gulf");
    for person in people.iter_mut().filter(|person| person.team().is_none()) {
        let pick = hash(person.look[0], person.look[1], 7.0) / LOCALS;
        if pick < 1.0 {
            let name = &person.clip().name;
            person.perform(local[(pick * local.len() as f32) as usize], name);
            person.look[3] = (person.held() as usize * 4) as f32;
        }
    }
}

pub fn figure(mesh: &mut Mesh, frame: Frame, who: &Who, pose: &Pose) {
    settle(&mut mesh.people, Person::new(frame, who, pose));
}

pub fn fan(mesh: &mut Mesh, frame: Frame, who: &Who, pick: f32) {
    figure(mesh, frame, who, &Pose::watching(pick));
}
