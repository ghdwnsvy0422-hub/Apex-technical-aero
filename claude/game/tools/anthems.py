import json
import subprocess
import urllib.parse
import urllib.request
from pathlib import Path

GAME = Path(__file__).resolve().parent.parent
SONGS = GAME / "data/anthems.json"
RAW = GAME / "assets_raw/anthems"
OUT = GAME / "data/sound/anthems"


def ask(address):
    return urllib.request.urlopen(urllib.request.Request(address, headers={"User-Agent": "asset-fetch"}), timeout=60).read()


def fetch(circuit, song):
    path = RAW / f"{circuit}.mp3"
    if not path.exists():
        name = song["page"].rsplit("/", 1)[1]
        files = json.loads(ask(f"https://archive.org/metadata/{name}/files"))["result"]
        best = max((file for file in files if file["name"].lower().endswith(".mp3")), key=lambda file: int(file.get("size", 0)))
        path.write_bytes(ask(f"https://archive.org/download/{name}/{urllib.parse.quote(best['name'])}"))
    return path


def main():
    RAW.mkdir(parents=True, exist_ok=True)
    data = json.loads(SONGS.read_text(encoding="utf-8"))
    pairs = [str(path) for circuit, song in data["circuits"].items() for path in (fetch(circuit, song["bundled"]), RAW / f"{circuit}.raw")]
    told = subprocess.run(["cargo", "run", "-q", "--example", "cut_song", "--", *pairs], cwd=GAME, check=True, stdout=subprocess.PIPE, text=True).stdout
    for line in told.splitlines():
        path, rate, bpm = line.rsplit(" ", 2)
        circuit = Path(path).stem
        data["circuits"][circuit]["bpm"] = float(bpm)
        subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "s16le", "-ar", rate, "-ac", "2", "-i", path, "-map_metadata", "-1", "-c:a", "libvorbis", "-q:a", "5", str(OUT / f"{circuit}.ogg")], check=True)
        print(circuit, bpm)
    SONGS.write_text(json.dumps(data, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
