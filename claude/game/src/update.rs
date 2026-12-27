use flate2::read::GzDecoder;
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};
use std::thread;
use std::time::Duration;

const LIST: &str = "assets/parts.json";
const FRESH: &str = "assets/update/fresh";
const OLD: &str = "assets/update/old";
const READY: &str = "assets/update/ready.json";
const TRIAL: &str = "assets/update/trial.json";
const TRIES: u32 = 3;
const NEWS: &str = "news.json";
const NEWS_SIZE: u64 = 1 << 20;
const EVERY: Duration = Duration::from_secs(600);
const LONGEST: Duration = Duration::from_secs(1800);
const PATIENCE: Duration = Duration::from_secs(15);
const PLACES: [&str; 2] = [
    "https://raw.githubusercontent.com/ghdwnsvy0422-hub/Apex-technical-aero/claude/brave-ritchie-ll94f8/claude/update/",
    "https://raw.githubusercontent.com/ghdwnsvy0422-hub/Apex-technical-aero/main/claude/update/",
];

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Part {
    pub path: String,
    pub sha: String,
    pub size: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pack: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct News {
    pub number: u64,
    #[serde(default)]
    pub whole: String,
    pub parts: Vec<Part>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Parts {
    pub number: u64,
    #[serde(default)]
    pub refused: u64,
    pub parts: Vec<Part>,
}

#[derive(Serialize, Deserialize)]
struct Trial {
    starts: u32,
    number: u64,
    changed: Vec<String>,
    before: Parts,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Begin {
    Go,
    Prove,
    Again,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Word {
    Share(f32),
    Ready,
    Trouble(String),
}

pub type Reach<'a> = &'a dyn Fn(&str) -> Result<Box<dyn Read>, String>;

fn read<T: DeserializeOwned>(path: &Path) -> Option<T> {
    serde_json::from_slice(&fs::read(path).ok()?).ok()
}

fn write(path: &Path, value: &impl Serialize) -> Result<(), String> {
    let told = |error: std::io::Error| format!("{}: {error}", path.display());
    let fresh = path.with_extension("new");
    fs::create_dir_all(path.parent().unwrap_or(Path::new("."))).map_err(told)?;
    let text = serde_json::to_vec_pretty(value).map_err(|error| error.to_string())?;
    File::create(&fresh).and_then(|mut file| file.write_all(&text).and_then(|_| file.sync_all())).map_err(told)?;
    fs::rename(&fresh, path).map_err(told)
}

fn shift(from: &Path, to: &Path) -> Result<(), String> {
    let told = |error: std::io::Error| format!("{}: {error}", to.display());
    fs::create_dir_all(to.parent().unwrap_or(Path::new("."))).map_err(told)?;
    fs::rename(from, to).map_err(told)
}

fn inside(path: &str) -> bool {
    !path.is_empty() && !path.contains(['\\', ':']) && Path::new(path).components().all(|part| matches!(part, Component::Normal(_)))
}

fn print_of(mut source: impl Read, taken: &mut dyn FnMut(&[u8]) -> std::io::Result<()>) -> std::io::Result<String> {
    let (mut print, mut piece) = (Sha256::new(), vec![0; 1 << 16]);
    loop {
        let count = source.read(&mut piece)?;
        if count == 0 {
            return Ok(print.finalize().iter().map(|byte| format!("{byte:02x}")).collect());
        }
        taken(&piece[..count])?;
        print.update(&piece[..count]);
    }
}

impl Parts {
    pub fn of(folder: &Path) -> Option<Parts> {
        read(&folder.join(LIST))
    }

    pub fn keep(&self, folder: &Path) -> Result<(), String> {
        write(&folder.join(LIST), self)
    }

    fn found(folder: &Path, news: &News) -> Parts {
        let whole = |part: &&Part| inside(&part.path) && is_whole(&folder.join(&part.path), part);
        Parts { number: 0, refused: 0, parts: news.parts.iter().filter(whole).cloned().collect() }
    }

    fn has(&self, wanted: &Part) -> bool {
        self.parts.iter().any(|part| part.path == wanted.path && part.sha == wanted.sha)
    }
}

fn is_whole(place: &Path, part: &Part) -> bool {
    fs::metadata(place).is_ok_and(|about| about.len() == part.size) && File::open(place).and_then(|file| print_of(file, &mut |_| Ok(()))).is_ok_and(|print| print == part.sha)
}

pub fn fetch(folder: &Path, news: &News, reach: Reach, told: &mut dyn FnMut(f32)) -> Result<bool, String> {
    let own = match Parts::of(folder) {
        Some(own) => own,
        None if folder.join(LIST).exists() => {
            let own = Parts::found(folder, news);
            own.keep(folder)?;
            own
        }
        None => return Ok(false),
    };
    if news.number <= own.number.max(own.refused) {
        return Ok(false);
    }
    if read::<News>(&folder.join(READY)).is_some_and(|ready| ready.number == news.number) {
        return Ok(true);
    }
    let wanted: Vec<&Part> = news.parts.iter().filter(|part| !own.has(part)).collect();
    if let Some(part) = wanted.iter().find(|part| !inside(&part.path)) {
        return Err(format!("업데이트에 잘못된 경로가 있습니다: {}", part.path));
    }
    if wanted.iter().any(|part| part.pack.is_none()) {
        return Err(format!("이번 업데이트는 새 파일을 통째로 받아야 합니다. {}", news.whole));
    }
    let _ = fs::remove_file(folder.join(READY));
    let total = wanted.iter().map(|part| part.size).sum::<u64>().max(1);
    let mut done = 0;
    for part in &wanted {
        let pack = part.pack.as_deref().unwrap_or_default();
        let target = folder.join(FRESH).join(&part.path);
        if is_whole(&target, part) {
            done += part.size;
            told(done as f32 / total as f32);
            continue;
        }
        let failed = |error: std::io::Error| format!("{}: {error}", part.path);
        fs::create_dir_all(target.parent().unwrap_or(folder)).map_err(failed)?;
        let source = GzDecoder::new(reach(pack)?).take(part.size + 1);
        let (mut file, mut size) = (File::create(&target).map_err(failed)?, 0);
        let print = print_of(source, &mut |piece| {
            file.write_all(piece)?;
            size += piece.len() as u64;
            told((done + size) as f32 / total as f32);
            Ok(())
        });
        let print = print.map_err(failed)?;
        file.sync_all().map_err(failed)?;
        if size != part.size || print != part.sha {
            return Err(format!("{}: 받은 파일이 온전하지 않습니다", part.path));
        }
        done += size;
    }
    write(&folder.join(READY), news)?;
    Ok(true)
}

fn apply(folder: &Path, news: &News, own: Parts) -> Result<(), String> {
    let wanted: Vec<&Part> = news.parts.iter().filter(|part| !own.has(part)).collect();
    if let Some(part) = wanted.iter().find(|part| !inside(&part.path) || !folder.join(FRESH).join(&part.path).is_file()) {
        return Err(format!("{}: 받아 둔 파일이 없습니다", part.path));
    }
    let _ = fs::remove_dir_all(folder.join(OLD));
    let changed = wanted.iter().map(|part| part.path.clone()).collect();
    let trial = Trial { starts: 0, number: news.number, changed, before: own };
    write(&folder.join(TRIAL), &trial)?;
    let moved = wanted.iter().try_for_each(|part| {
        let place = folder.join(&part.path);
        if place.exists() {
            shift(&place, &folder.join(OLD).join(&part.path))?;
        }
        shift(&folder.join(FRESH).join(&part.path), &place)
    });
    let list = Parts { number: news.number, refused: 0, parts: news.parts.iter().map(|part| Part { pack: None, ..part.clone() }).collect() };
    let _ = moved.is_ok().then(|| fs::remove_dir_all(folder.join(FRESH)));
    moved.and_then(|_| list.keep(folder)).inspect_err(|_| {
        restore(folder, &trial, trial.before.refused);
    })
}

fn restore(folder: &Path, trial: &Trial, refused: u64) -> Begin {
    let aside = folder.join(FRESH);
    let _ = fs::remove_dir_all(&aside);
    for path in trial.changed.iter().filter(|path| inside(path)) {
        let (place, old) = (folder.join(path), folder.join(OLD).join(path));
        let fresh = old.exists() || !trial.before.parts.iter().any(|part| part.path == *path);
        if fresh && place.exists() {
            let _ = shift(&place, &aside.join(path)).inspect_err(|error| eprintln!("{error}"));
        }
        if old.exists() {
            let _ = shift(&old, &place).inspect_err(|error| eprintln!("{error}"));
        }
    }
    if let Err(error) = (Parts { refused, ..trial.before.clone() }).keep(folder) {
        eprintln!("{error}");
        return Begin::Go;
    }
    let _ = fs::remove_file(folder.join(TRIAL));
    Begin::Again
}

pub fn begin(folder: &Path) -> Begin {
    let Some(own) = Parts::of(folder) else { return Begin::Go };
    if let Some(news) = read::<News>(&folder.join(READY)) {
        if let Some(mut trial) = read::<Trial>(&folder.join(TRIAL)).filter(|trial| trial.starts > 0) {
            eprintln!("version {} was never proved, going back to {} first", trial.number, trial.before.number);
            trial.starts = trial.starts.max(TRIES);
            let _ = write(&folder.join(TRIAL), &trial).inspect_err(|error| eprintln!("{error}"));
            let _ = fs::remove_file(folder.join(READY));
            return restore(folder, &trial, trial.number);
        }
        let _ = fs::remove_file(folder.join(READY));
        if news.number > own.number {
            match apply(folder, &news, own) {
                Ok(()) => return Begin::Again,
                Err(error) => eprintln!("{error}"),
            }
        }
        return Begin::Go;
    }
    let Some(mut trial) = read::<Trial>(&folder.join(TRIAL)) else { return Begin::Go };
    if trial.starts == 0 && own.number != trial.number {
        return restore(folder, &trial, trial.before.refused);
    }
    trial.starts += 1;
    if trial.starts > TRIES {
        eprintln!("version {} never came up, going back to {}", trial.number, trial.before.number);
        return restore(folder, &trial, trial.number);
    }
    let _ = write(&folder.join(TRIAL), &trial).inspect_err(|error| eprintln!("{error}"));
    Begin::Prove
}

pub fn settle(folder: &Path) {
    if folder.join(TRIAL).exists() {
        let _ = fs::remove_file(folder.join(TRIAL));
        let _ = fs::remove_dir_all(folder.join(OLD));
    }
}

pub fn folder() -> Option<PathBuf> {
    std::env::current_exe().ok()?.parent().map(PathBuf::from)
}

pub fn again() -> Result<(), String> {
    let program = folder().ok_or("게임 폴더를 찾지 못했습니다")?.join("Apex.exe");
    std::process::Command::new(&program).args(std::env::args_os().skip(1)).spawn().map(drop).map_err(|error| format!("{}: {error}", program.display()))
}

fn ask(agent: &ureq::Agent, place: &str, name: &str) -> Result<Box<dyn Read>, String> {
    let answer = agent.get(format!("{place}{name}")).header("User-Agent", "asset-fetch").call().map_err(|error| format!("{name}: {error}"))?;
    Ok(Box::new(answer.into_body().into_reader()))
}

fn look(folder: &Path, told: &mut dyn FnMut(f32)) -> Result<bool, String> {
    let tls = ureq::tls::TlsConfig::builder().root_certs(ureq::tls::RootCerts::PlatformVerifier).build();
    let agent = ureq::Agent::new_with_config(ureq::Agent::config_builder().tls_config(tls).timeout_connect(Some(PATIENCE)).timeout_recv_response(Some(PATIENCE)).timeout_recv_body(Some(LONGEST)).build());
    let own = std::env::var("APEX_UPDATES").ok();
    let places = own.as_deref().map_or(PLACES.to_vec(), |place| vec![place]);
    let mut last = String::new();
    for place in places {
        let heard = ask(&agent, place, NEWS).and_then(|answer| serde_json::from_reader::<_, News>(answer.take(NEWS_SIZE)).map_err(|error| error.to_string()));
        match heard {
            Ok(news) => return fetch(folder, &news, &|name| ask(&agent, place, name), told),
            Err(error) => last = error,
        }
    }
    println!("no news of updates: {last}");
    Ok(false)
}

pub fn watch() -> Option<Receiver<Word>> {
    let folder = folder().filter(|folder| folder.join(LIST).exists())?;
    let (send, receive) = channel();
    thread::spawn(move || {
        let mut said = String::new();
        loop {
            let mut shown = 0.0;
            let found = look(&folder, &mut |share| {
                if share >= shown + 0.05 || share >= 1.0 {
                    shown = share;
                    let _ = send.send(Word::Share(share));
                }
            });
            match found {
                Ok(true) => {
                    let _ = send.send(Word::Ready);
                    return;
                }
                Ok(false) => {}
                Err(error) => {
                    eprintln!("update: {error}");
                    if error != said && send.send(Word::Trouble(error.clone())).is_err() {
                        return;
                    }
                    said = error;
                }
            }
            thread::sleep(EVERY);
        }
    });
    Some(receive)
}
