use glam::Vec3;
use serde::Deserialize;

pub const SPACING: f32 = 2.0;
pub const KERB_WIDTH: f32 = 1.3;
pub const PIT_LANE: f32 = 17.0;
pub const GARAGE: f32 = 7.0;
pub const PIT_DEPTH: f32 = 14.0;

const WIDTHS: (f32, f32) = (9.0, 18.0);
const LENGTHS: (f32, f32) = (1200.0, 8000.0);
const OFFICIAL_SLACK: f32 = 0.015;
const ROWS: (usize, usize) = (4, 30);
const TIGHTEST: f32 = 11.0;
const STEEPEST: f32 = 0.12;
const LOOSEST_CLOSE: f32 = 12.0;
const LOOSEST_HEIGHT: f32 = 0.5;
const GARAGES_NEEDED: usize = 44;
const PATH_STEP: (f32, f32) = (0.5, 40.0);
const PATH_POINTS: usize = 20;
const PATH_TIGHTEST: f32 = 7.0;
const PATH_STEEPEST: f32 = 0.20;
const PATH_ROOM: f32 = 0.6;
const OVERPASS: f32 = 4.0;

pub const BUNDLED: [(&str, &str); 25] = [
    ("aurora_speedway", include_str!("../data/tracks/aurora_speedway.json")),
    ("melbourne", include_str!("../data/tracks/melbourne.json")),
    ("shanghai", include_str!("../data/tracks/shanghai.json")),
    ("suzuka", include_str!("../data/tracks/suzuka.json")),
    ("bahrain", include_str!("../data/tracks/bahrain.json")),
    ("jeddah", include_str!("../data/tracks/jeddah.json")),
    ("miami", include_str!("../data/tracks/miami.json")),
    ("montreal", include_str!("../data/tracks/montreal.json")),
    ("monaco", include_str!("../data/tracks/monaco.json")),
    ("barcelona", include_str!("../data/tracks/barcelona.json")),
    ("spielberg", include_str!("../data/tracks/spielberg.json")),
    ("silverstone", include_str!("../data/tracks/silverstone.json")),
    ("spa", include_str!("../data/tracks/spa.json")),
    ("budapest", include_str!("../data/tracks/budapest.json")),
    ("zandvoort", include_str!("../data/tracks/zandvoort.json")),
    ("monza", include_str!("../data/tracks/monza.json")),
    ("madrid", include_str!("../data/tracks/madrid.json")),
    ("baku", include_str!("../data/tracks/baku.json")),
    ("singapore", include_str!("../data/tracks/singapore.json")),
    ("austin", include_str!("../data/tracks/austin.json")),
    ("mexico", include_str!("../data/tracks/mexico.json")),
    ("interlagos", include_str!("../data/tracks/interlagos.json")),
    ("las_vegas", include_str!("../data/tracks/las_vegas.json")),
    ("lusail", include_str!("../data/tracks/lusail.json")),
    ("yas_marina", include_str!("../data/tracks/yas_marina.json")),
];

#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Countryside,
    Street,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    Left,
    Right,
}

impl Side {
    pub fn right() -> Side {
        Side::Right
    }

    pub fn index(self) -> usize {
        (self == Side::Right) as usize
    }
}

#[derive(Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Segment {
    pub kind: String,
    #[serde(default)]
    pub length_m: f32,
    #[serde(default)]
    pub offset_m: f32,
    #[serde(default)]
    pub angle_deg: f32,
    #[serde(default)]
    pub radius_m: f32,
    #[serde(default)]
    pub banking_deg: f32,
    #[serde(default)]
    pub elevation_m: f32,
}

impl Segment {
    fn length(&self) -> f32 {
        if self.kind == "corner" {
            self.angle_deg.to_radians().abs() * self.radius_m
        } else {
            self.length_m
        }
    }
}

#[derive(Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Stand {
    pub at_m: f32,
    pub length_m: f32,
    pub gap_m: f32,
    pub rows: usize,
    pub side: Side,
    #[serde(default)]
    pub open: bool,
}

#[derive(Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct BigScreen {
    pub at_m: f32,
    pub back_m: f32,
    pub side: Side,
}

#[derive(Deserialize, Clone, Copy, Debug)]
#[serde(deny_unknown_fields)]
pub struct Tunnel {
    pub from_m: f32,
    pub to_m: f32,
}

#[derive(Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Shore {
    pub level_m: f32,
    #[serde(default)]
    pub inside: Vec<[f32; 2]>,
    #[serde(default)]
    pub outside: Vec<[f32; 2]>,
}

#[derive(Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Surroundings {
    pub kind: Kind,
    #[serde(default)]
    pub runoff: Runoff,
    #[serde(default)]
    pub dry: f32,
    #[serde(default)]
    pub watered: bool,
    #[serde(default)]
    pub forest: f32,
    pub firs: Option<f32>,
    #[serde(default)]
    pub dunes: f32,
    #[serde(default)]
    pub neon: bool,
    #[serde(default)]
    pub urban: bool,
    #[serde(default)]
    pub limestone: bool,
    #[serde(default)]
    pub stands: Vec<Stand>,
    #[serde(default)]
    pub screens: Vec<BigScreen>,
    #[serde(default)]
    pub gantries_m: Vec<f32>,
    pub tunnel: Option<Tunnel>,
    pub shore: Option<Shore>,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Default, Debug)]
#[serde(default, deny_unknown_fields)]
pub struct Runoff {
    pub paved: bool,
    pub coat: Coat,
    pub kerb: Kerb,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Default, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Coat {
    #[default]
    Bare,
    Blue,
    Stripes,
    Aqua,
    Green,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Default, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Kerb {
    #[default]
    RedWhite,
    RedYellow,
    BlueWhite,
    RedWhiteBlue,
    RedWhiteGreen,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Roof {
    Flat,
    Wave,
    Sail,
    Pitched,
    Blade,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Face {
    Glass,
    Fins,
    Bands,
    Frames,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Gate {
    Truss,
    Beam,
    Arch,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Trim {
    Silver = 0,
    Black = 1,
    Navy = 4,
    Red = 5,
    Green = 6,
    Sand = 7,
    Teal = 8,
    Orange = 9,
    White = 10,
    Blue = 11,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
pub struct House {
    pub floors: u32,
    pub roof: Roof,
    pub trim: Trim,
    pub gate: Gate,
    pub face: Face,
}

impl Default for House {
    fn default() -> House {
        House { floors: 2, roof: Roof::Flat, trim: Trim::Red, gate: Gate::Truss, face: Face::Glass }
    }
}

fn usual_bay() -> f32 {
    GARAGE
}

#[derive(Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Pit {
    #[serde(default = "Side::right")]
    pub side: Side,
    pub from_m: f32,
    pub to_m: f32,
    pub building_at_m: f32,
    pub garages: usize,
    #[serde(default = "usual_bay")]
    pub bay_m: f32,
    pub lane_speed_kph: f32,
    #[serde(default)]
    pub house: House,
}

#[derive(Deserialize, Clone, Copy, Debug)]
#[serde(deny_unknown_fields)]
pub struct Bank {
    pub from_m: f32,
    pub to_m: f32,
    pub angle_deg: f32,
}

#[derive(Deserialize, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub struct Course {
    pub schema_version: u32,
    pub id: String,
    pub name: String,
    #[serde(rename = "type")]
    pub style: String,
    pub width_m: f32,
    pub race_laps: u32,
    #[serde(default)]
    pub official_m: Option<f32>,
    pub sector_count: u32,
    #[serde(default)]
    pub segments: Vec<Segment>,
    #[serde(default)]
    pub path: Vec<[f32; 3]>,
    #[serde(default)]
    pub banks: Vec<Bank>,
    pub surroundings: Surroundings,
    pub pit: Option<Pit>,
}

pub struct Walk {
    pub points: Vec<Vec3>,
    pub banks: Vec<f32>,
    pub end: Vec3,
}

fn direction(heading: f32) -> Vec3 {
    Vec3::new(heading.sin(), 0.0, -heading.cos())
}

fn right_of(heading: f32) -> Vec3 {
    Vec3::new(heading.cos(), 0.0, heading.sin())
}

fn turn_right(v: Vec3, angle: f32) -> Vec3 {
    let (s, c) = angle.sin_cos();
    Vec3::new(v.x * c - v.z * s, v.y, v.x * s + v.z * c)
}

fn curve(a: Vec3, b: Vec3, c: Vec3, d: Vec3, t: f32) -> Vec3 {
    let (t2, t3) = (t * t, t * t * t);
    (b * 2.0 + (c - a) * t + (a * 2.0 - b * 5.0 + c * 4.0 - d) * t2 + (b * 3.0 - a - c * 3.0 + d) * t3) * 0.5
}

fn flat(v: Vec3) -> Vec3 {
    Vec3::new(v.x, 0.0, v.z)
}

fn within<T: PartialOrd>(value: T, (low, high): (T, T)) -> bool {
    value >= low && value <= high
}

impl Course {
    pub fn parse(text: &str) -> Result<Course, String> {
        let course: Course = serde_json::from_str(text)
            .map_err(|error| format!("{}번째 줄 {}번째 칸을 읽을 수 없습니다: {error}", error.line(), error.column()))?;
        let mut problems = course.shape_problems();
        if problems.is_empty() {
            problems = course.layout_problems();
        }
        if problems.is_empty() {
            return Ok(course);
        }
        Err(problems.join("\n"))
    }

    pub fn named(name: &str) -> Result<Course, String> {
        if name.ends_with(".json") {
            let text = crate::host::fs::read_to_string(name).map_err(|error| format!("{name}: {error}"))?;
            return Course::parse(&text).map_err(|reason| format!("{name}\n{reason}"));
        }
        let known = BUNDLED.map(|(id, _)| id).join(", ");
        let (_, text) = BUNDLED.iter().find(|(id, _)| *id == name).ok_or(format!("{name} 트랙이 없습니다. 고를 수 있는 트랙: {known}"))?;
        Course::parse(text).map_err(|reason| format!("{name}\n{reason}"))
    }

    pub fn after(id: &str) -> &'static str {
        let at = BUNDLED.iter().position(|(known, _)| *known == id).map_or(0, |at| at + 1);
        BUNDLED[at % BUNDLED.len()].0
    }

    pub fn is_street(&self) -> bool {
        self.surroundings.kind == Kind::Street
    }

    pub fn is_surveyed(&self) -> bool {
        !self.path.is_empty()
    }

    fn survey(&self) -> Vec<Vec3> {
        self.path.iter().map(|[east, north, height]| Vec3::new(*east, *height, -*north)).collect()
    }

    fn walk_path(&self) -> Walk {
        const FINE: usize = 12;
        let marks = self.survey();
        let n = marks.len();
        let dense: Vec<Vec3> = (0..n * FINE)
            .map(|i| {
                let k = i / FINE;
                let at = |o: usize| marks[(k + n + o - 1) % n];
                curve(at(0), at(1), at(2), at(3), (i % FINE) as f32 / FINE as f32)
            })
            .collect();
        let mut passed = vec![0.0];
        for i in 0..dense.len() {
            passed.push(passed[i] + flat(dense[(i + 1) % dense.len()] - dense[i]).length());
        }
        let length = passed[dense.len()];
        let count = (length / SPACING).round().max(4.0) as usize;
        let mut k = 0;
        let points = (0..count)
            .map(|i| {
                let s = i as f32 / count as f32 * length;
                while passed[k + 1] < s {
                    k += 1;
                }
                let t = (s - passed[k]) / (passed[k + 1] - passed[k]).max(1e-6);
                dense[k].lerp(dense[(k + 1) % dense.len()], t)
            })
            .collect();
        let banks = (0..count)
            .map(|i| {
                let s = i as f32 * length / count as f32;
                self.banks.iter().filter(|b| s >= b.from_m && s <= b.to_m).map(|b| b.angle_deg.to_radians()).sum()
            })
            .collect();
        Walk { points, banks, end: dense[0] }
    }

    pub fn walk(&self) -> Walk {
        if self.is_surveyed() {
            return self.walk_path();
        }
        let mut points = Vec::new();
        let mut banks = Vec::new();
        let mut cursor = Vec3::ZERO;
        let mut heading = 0.0f32;
        for segment in &self.segments {
            let rise = Vec3::Y * segment.elevation_m;
            let steps = ((segment.length() / SPACING).round() as usize).max(2);
            if segment.kind == "corner" {
                let turn = segment.angle_deg.to_radians();
                let centre = cursor + right_of(heading) * segment.radius_m * turn.signum();
                let spoke = cursor - centre;
                for i in 0..steps {
                    let t = i as f32 / steps as f32;
                    points.push(centre + turn_right(spoke, turn * t) + rise * t);
                    banks.push(segment.banking_deg.to_radians());
                }
                cursor = centre + turn_right(spoke, turn) + rise;
                heading += turn;
            } else {
                let sway = if segment.kind == "chicane" { segment.offset_m } else { 0.0 };
                for i in 0..steps {
                    let t = i as f32 / steps as f32;
                    let side = right_of(heading) * sway * (std::f32::consts::PI * t).sin();
                    points.push(cursor + direction(heading) * segment.length_m * t + side + rise * t);
                    banks.push(0.0);
                }
                cursor += direction(heading) * segment.length_m + rise;
            }
        }
        Walk { points, banks, end: cursor }
    }

    fn shape_problems(&self) -> Vec<String> {
        let mut found = Vec::new();
        let mut want = |fine: bool, reason: String| {
            if !fine {
                found.push(reason);
            }
        };
        want(self.schema_version == 1, format!("schema_version이 {}입니다. 1만 읽을 수 있습니다.", self.schema_version));
        want(!self.id.is_empty() && self.id.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_'), format!("id '{}'는 영어 소문자, 숫자, 밑줄로만 적어야 합니다.", self.id));
        want(!self.name.is_empty() && self.name.is_ascii(), format!("name '{}'은 비어 있지 않은 영어 이름이어야 합니다.", self.name));
        want(within(self.width_m, WIDTHS), format!("width_m {}가 범위를 벗어났습니다. {}~{} m로 적어야 합니다.", self.width_m, WIDTHS.0, WIDTHS.1));
        want(within(self.race_laps, (1, 99)), format!("race_laps {}가 범위를 벗어났습니다. 1~99로 적어야 합니다.", self.race_laps));
        want(self.sector_count == 3, format!("sector_count가 {}입니다. 3이어야 합니다.", self.sector_count));
        if self.is_surveyed() {
            want(self.segments.is_empty(), "segments와 path를 함께 적을 수 없습니다. 하나만 적어야 합니다.".into());
            want(self.path.len() >= PATH_POINTS, format!("path의 점이 {}개입니다. {PATH_POINTS}개 이상이어야 합니다.", self.path.len()));
            let marks = self.survey();
            for at in 0..marks.len() {
                let next = marks[(at + 1) % marks.len()];
                let gap = flat(next - marks[at]).length();
                let last = at + 1 == marks.len();
                if !within(gap, PATH_STEP) {
                    let place = if last { "path의 끝과 첫 점".into() } else { format!("path의 {}번째 점과 앞 점", at + 2) };
                    want(false, format!("{place} 사이가 {gap:.1} m입니다. {}~{} m여야 합니다.", PATH_STEP.0, PATH_STEP.1));
                    break;
                }
                let slope = (next.y - marks[at].y).abs() / gap;
                if slope > PATH_STEEPEST {
                    want(false, format!("path의 {}번째 점 다음이 너무 가파릅니다. 기울기가 {:.0}%인데 {:.0}%까지만 됩니다.", at + 1, slope * 100.0, PATH_STEEPEST * 100.0));
                    break;
                }
            }
        } else {
            want(self.segments.len() >= 3, "segments에 구간이 3개 이상 있어야 합니다.".into());
        }
        for (at, segment) in self.segments.iter().enumerate() {
            let place = format!("{}번째 구간", at + 1);
            match segment.kind.as_str() {
                "corner" => {
                    want(within(segment.radius_m, (TIGHTEST, 2000.0)), format!("{place}의 radius_m {}가 범위를 벗어났습니다. {TIGHTEST}~2000 m로 적어야 합니다.", segment.radius_m));
                    want(within(segment.angle_deg.abs(), (1.0, 200.0)), format!("{place}의 angle_deg {}가 범위를 벗어났습니다. 1~200도(왼쪽은 음수)로 적어야 합니다.", segment.angle_deg));
                    want(within(segment.banking_deg.abs(), (0.0, 12.0)), format!("{place}의 banking_deg {}가 범위를 벗어났습니다. 12도까지만 됩니다.", segment.banking_deg));
                }
                "straight" | "chicane" => {
                    want(within(segment.length_m, (4.0, 3000.0)), format!("{place}의 length_m {}가 범위를 벗어났습니다. 4~3000 m로 적어야 합니다.", segment.length_m));
                    let sway = if segment.kind == "chicane" { segment.length_m * 0.25 } else { 0.0 };
                    want(segment.offset_m.abs() <= sway.max(0.0), format!("{place}의 offset_m {}가 너무 큽니다. {sway} m까지만 됩니다.", segment.offset_m));
                }
                other => want(false, format!("{place}의 kind '{other}'를 모릅니다. straight, corner, chicane 가운데 하나여야 합니다.")),
            }
            let slope = segment.elevation_m.abs() / segment.length().max(0.1);
            want(slope <= STEEPEST || segment.length() < 0.1, format!("{place}이 너무 가파릅니다. 길이 {:.0} m에 높이 {} m인데, 기울기는 {:.0}%까지만 됩니다.", segment.length(), segment.elevation_m, STEEPEST * 100.0));
        }
        for (at, stand) in self.surroundings.stands.iter().enumerate() {
            let place = format!("stands의 {}번째 관중석", at + 1);
            want(within(stand.rows, ROWS), format!("{place}의 rows {}가 범위를 벗어났습니다. {}~{}줄로 적어야 합니다.", stand.rows, ROWS.0, ROWS.1));
            want(within(stand.length_m, (12.0, 600.0)), format!("{place}의 length_m {}가 범위를 벗어났습니다. 12~600 m로 적어야 합니다.", stand.length_m));
            want(within(stand.gap_m, (0.5, 60.0)), format!("{place}의 gap_m {}가 범위를 벗어났습니다. 0.5~60 m로 적어야 합니다.", stand.gap_m));
        }
        if let Some(pit) = &self.pit {
            want(pit.garages >= GARAGES_NEEDED, format!("pit의 garages가 {}입니다. 11개 팀이 4칸씩 쓰므로 {GARAGES_NEEDED}칸 이상이어야 합니다.", pit.garages));
            want(within(pit.lane_speed_kph, (30.0, 120.0)), format!("pit의 lane_speed_kph {}가 범위를 벗어났습니다. 30~120으로 적어야 합니다.", pit.lane_speed_kph));
        }
        found
    }

    fn path_problems(&self) -> Vec<String> {
        let points = self.walk_path().points;
        let n = points.len();
        let length = n as f32 * SPACING;
        if !within(length, LENGTHS) {
            return vec![format!("한 바퀴가 {length:.0} m입니다. {}~{} m여야 합니다.", LENGTHS.0, LENGTHS.1)];
        }
        if let Some(official) = self.official_m.filter(|official| (length / official - 1.0).abs() > OFFICIAL_SLACK) {
            return vec![format!("official_m {official:.0}가 path의 길이 {length:.0} m와 너무 다릅니다. 차이가 {:.1}% 안이어야 합니다.", OFFICIAL_SLACK * 100.0)];
        }
        let mut found = Vec::new();
        let turns = self.path_turns(&points);
        let sharpest = (0..n).map(|i| (0..4).map(|k| turns[(i + k) % n]).sum::<f32>().abs()).enumerate().max_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((at, turn)) = sharpest {
            let radius = 4.0 * SPACING / turn.max(1e-6);
            if radius < PATH_TIGHTEST {
                found.push(format!("path가 {:.0} m 지점에서 너무 급하게 꺾입니다. 반지름이 {radius:.1} m인데 {PATH_TIGHTEST} m 이상이어야 합니다.", at as f32 * SPACING));
            }
        }
        found.extend(self.crowding(&points));
        if found.is_empty() {
            found.extend(self.scenery_problems(length));
        }
        found
    }

    fn path_turns(&self, points: &[Vec3]) -> Vec<f32> {
        let n = points.len();
        (0..n)
            .map(|i| {
                let a = flat(points[i] - points[(i + n - 1) % n]);
                let b = flat(points[(i + 1) % n] - points[i]);
                (a.x * b.z - a.z * b.x).atan2(a.dot(b))
            })
            .collect()
    }

    fn layout_problems(&self) -> Vec<String> {
        if self.is_surveyed() {
            return self.path_problems();
        }
        let mut found = Vec::new();
        let turned: f32 = self.segments.iter().filter(|s| s.kind == "corner").map(|s| s.angle_deg).sum();
        if (turned.abs() - 360.0).abs() > 0.5 {
            return vec![format!("코너 각도의 합이 {turned:.1}도입니다. 한 바퀴를 돌아오려면 360도나 -360도여야 합니다.")];
        }
        let walk = self.walk();
        let gap = walk.end * Vec3::new(1.0, 0.0, 1.0);
        if gap.length() > LOOSEST_CLOSE {
            found.push(format!("끝과 출발선이 이어지지 않습니다. 끝이 출발선에서 오른쪽으로 {:.1} m, 앞으로 {:.1} m 떨어져 있습니다. {LOOSEST_CLOSE} m 안으로 들어와야 합니다.", gap.x, -gap.z));
        }
        if walk.end.y.abs() > LOOSEST_HEIGHT {
            found.push(format!("한 바퀴를 돌면 높이가 {:.1} m 달라집니다. elevation_m의 합이 0이어야 합니다.", walk.end.y));
        }
        let length: f32 = self.segments.iter().map(Segment::length).sum();
        if !within(length, LENGTHS) {
            found.push(format!("한 바퀴가 {length:.0} m입니다. {}~{} m여야 합니다.", LENGTHS.0, LENGTHS.1));
        }
        if found.is_empty() {
            found.extend(self.crowding(&walk.points));
            found.extend(self.scenery_problems(length));
        }
        found
    }

    fn segment_at(&self, point: usize) -> usize {
        let mut passed = 0;
        for (at, segment) in self.segments.iter().enumerate() {
            passed += ((segment.length() / SPACING).round() as usize).max(2);
            if point < passed {
                return at + 1;
            }
        }
        self.segments.len()
    }

    fn crowding(&self, points: &[Vec3]) -> Option<String> {
        let n = points.len();
        let spare = if self.is_surveyed() { PATH_ROOM } else { 4.0 };
        let room = self.width_m + 2.0 * KERB_WIDTH + spare;
        let apart = (room * std::f32::consts::PI * 0.5 / SPACING) as usize + 4;
        let mut worst = (f32::MAX, 0, 0);
        for i in 0..n {
            for k in i + apart..n.min(n + i - apart) {
                let gap = flat(points[i] - points[k]);
                if self.is_surveyed() && (points[i].y - points[k].y).abs() > OVERPASS {
                    continue;
                }
                if gap.length_squared() < worst.0 {
                    worst = (gap.length_squared(), i, k);
                }
            }
        }
        let gap = worst.0.sqrt();
        (gap < room).then(|| {
            if self.is_surveyed() {
                return format!("path의 {} m 지점과 {} m 지점이 너무 가깝습니다. 중심선 사이가 {gap:.1} m인데 {room:.1} m 이상이어야 합니다.", worst.1 as f32 * SPACING, worst.2 as f32 * SPACING);
            }
            format!("{}번째 구간과 {}번째 구간이 너무 가깝습니다. 중심선 사이가 {gap:.1} m인데 {room:.1} m 이상이어야 합니다.", self.segment_at(worst.1), self.segment_at(worst.2))
        })
    }

    fn scenery_problems(&self, length: f32) -> Vec<String> {
        let mut found = Vec::new();
        let on_lap = |at: f32| within(at, (-length * 0.5, length));
        for (at, stand) in self.surroundings.stands.iter().enumerate() {
            if !on_lap(stand.at_m) || stand.length_m > length * 0.5 {
                found.push(format!("stands의 {}번째 관중석이 트랙 밖에 있습니다. at_m {}는 한 바퀴 {length:.0} m 안이어야 합니다.", at + 1, stand.at_m));
            }
            let inside_pit = self.pit.as_ref().is_some_and(|pit| stand.side == pit.side && pit.from_m < stand.at_m + stand.length_m && stand.at_m < pit.to_m);
            if inside_pit {
                found.push(format!("stands의 {}번째 관중석이 pit과 겹칩니다. side를 반대로 하거나 옮겨야 합니다.", at + 1));
            }
        }
        for (at, screen) in self.surroundings.screens.iter().enumerate() {
            if !on_lap(screen.at_m) {
                found.push(format!("screens의 {}번째 화면이 트랙 밖에 있습니다. at_m {}를 고쳐야 합니다.", at + 1, screen.at_m));
            }
        }
        for at in &self.surroundings.gantries_m {
            if !on_lap(*at) {
                found.push(format!("gantries_m의 {at}가 한 바퀴 {length:.0} m 밖에 있습니다."));
            }
        }
        if let Some(pit) = &self.pit {
            if !on_lap(pit.from_m) || pit.from_m >= pit.to_m || pit.to_m - pit.from_m > length * 0.5 {
                found.push(format!("pit의 from_m {}, to_m {}가 맞지 않습니다. from_m이 더 작고 트랙 안이어야 합니다.", pit.from_m, pit.to_m));
            } else if self.is_street() && !self.is_surveyed() && self.bend(length, pit.from_m, pit.to_m) > 6.0 {
                found.push(format!("pit이 코너에 걸쳐 있습니다. {}~{} m 구간이 직선이어야 합니다.", pit.from_m, pit.to_m));
            }
            if !within(pit.house.floors, (1, 4)) {
                found.push(format!("pit 건물이 {}층입니다. 1~4층이어야 합니다.", pit.house.floors));
            }
            let building = (pit.building_at_m, pit.building_at_m + pit.garages as f32 * pit.bay_m);
            if !within(pit.bay_m, (4.0, 8.0)) {
                found.push(format!("pit의 bay_m이 {}입니다. 4~8 m여야 합니다.", pit.bay_m));
            }
            if building.0 < pit.from_m || building.1 > pit.to_m {
                found.push(format!("pit 건물이 {:.0}~{:.0} m를 차지해서 pit 구간 {}~{} m를 벗어납니다. garages나 building_at_m을 고쳐야 합니다.", building.0, building.1, pit.from_m, pit.to_m));
            }
        }
        for (at, bank) in self.banks.iter().enumerate() {
            if bank.from_m < 0.0 || bank.from_m >= bank.to_m || bank.to_m > length || !within(bank.angle_deg.abs(), (0.0, 20.0)) {
                found.push(format!("banks의 {}번째 구간이 맞지 않습니다. 트랙 안이어야 하고 angle_deg는 20도까지만 됩니다.", at + 1));
            }
        }
        if let Some(tunnel) = self.surroundings.tunnel {
            let long = tunnel.to_m - tunnel.from_m;
            if !within(long, (30.0, 400.0)) || tunnel.from_m < 0.0 || tunnel.to_m > length {
                found.push(format!("tunnel의 from_m {}, to_m {}가 맞지 않습니다. 길이가 30~400 m이고 트랙 안이어야 합니다.", tunnel.from_m, tunnel.to_m));
            } else if !self.is_surveyed() && self.bend(length, tunnel.from_m, tunnel.to_m) > 2.0 {
                found.push(format!("tunnel이 코너에 걸쳐 있습니다. {}~{} m 구간이 직선이어야 합니다.", tunnel.from_m, tunnel.to_m));
            }
        }
        if let Some(shore) = &self.surroundings.shore {
            for (name, line) in [("inside", &shore.inside), ("outside", &shore.outside)] {
                let ordered = line.windows(2).all(|pair| pair[0][0] < pair[1][0]);
                let sound = line.iter().all(|[s, away]| within(*s, (0.0, length)) && *away >= self.width_m);
                if !ordered || !sound {
                    found.push(format!("shore의 {name}은 [트랙 위치 m, 물가까지 거리 m]를 위치 순서대로 적어야 하고, 거리는 도로 폭 {} m보다 커야 합니다.", self.width_m));
                }
            }
        }
        found
    }

    fn bend(&self, length: f32, from: f32, to: f32) -> f32 {
        let mut at = 0.0;
        let mut total = 0.0;
        for segment in &self.segments {
            let end = at + segment.length();
            if segment.kind != "straight" {
                for shift in [-length, 0.0, length] {
                    let shared = (to.min(end + shift) - from.max(at + shift)).max(0.0);
                    let turn = if segment.kind == "corner" { segment.angle_deg.abs() } else { 45.0 };
                    total += turn * shared / segment.length();
                }
            }
            at = end;
        }
        total
    }
}
