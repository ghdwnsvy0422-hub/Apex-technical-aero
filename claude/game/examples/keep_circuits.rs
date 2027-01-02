use apex::{track::Track, world::World};
use std::time::Instant;

fn main() -> Result<(), String> {
    let mut wishes = std::env::args().skip(1);
    let folder = wishes.next().ok_or("어느 폴더에 둘지 적어야 합니다.")?;
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    for id in wishes {
        let track = Track::named(&id)?;
        let start = Instant::now();
        let bytes = World::build(&track).pack(&track);
        let built = start.elapsed().as_secs_f32();
        let start = Instant::now();
        World::unpack(&bytes, &track).ok_or("저장한 서킷을 다시 읽지 못했습니다.")?;
        println!("{id} build {built:.1} s, read {:.2} s, {:.1} MB", start.elapsed().as_secs_f32(), bytes.len() as f32 / 1e6);
        std::fs::write(format!("{folder}/{id}.bin"), bytes).map_err(|e| e.to_string())?;
    }
    Ok(())
}
