use apex::{assets, coat::Coat, people, render::COATS};
use std::io::Write;

fn told(out: &mut impl Write, name: &str, srgb: bool, size: (u32, u32), levels: u32, drop: u32, data: &[u8]) -> std::io::Result<()> {
    let mut at = 0;
    for level in 0..levels {
        let (w, h) = ((size.0 >> level).max(1), (size.1 >> level).max(1));
        let bytes = (w * h * 4) as usize;
        if level >= drop {
            writeln!(out, "{name} {} {w} {h}", srgb as u32)?;
            out.write_all(&data[at..at + bytes])?;
        }
        at += bytes;
    }
    assert_eq!(at, data.len());
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut out = std::io::stdout().lock();
    for name in std::env::args().skip(1) {
        if let Some(surface) = name.strip_prefix("surface_") {
            let made = assets::surface(surface, Coat::Plain)?;
            for (sheet, srgb) in [(made.colour, true), (made.normal, false)] {
                told(&mut out, &name, srgb, (sheet.width, sheet.height), sheet.levels, Coat::Phone.pared(), &sheet.data)?;
            }
            std::fs::remove_file(assets::folder().join(format!("cache/{name}_plain.bin")))?;
        } else if let Some(livery) = name.strip_prefix("livery_") {
            let (_, w, h, levels) = COATS[livery.ends_with("_ground") as usize];
            let sheet = assets::sheet(livery, (w, h), levels, Coat::Plain)?;
            told(&mut out, &name, true, (w, h), levels, 0, &sheet.data)?;
        } else {
            let figures = people::table().figures.len();
            for number in 0..figures {
                let made = people::dress_sheets(number, false)?;
                for (data, srgb) in made.chunks(made.len() / 2).zip([true, false]) {
                    told(&mut out, &name, srgb, people::SHEET, people::SHEET_LEVELS, Coat::Phone.pared(), data)?;
                }
            }
        }
    }
    Ok(())
}
