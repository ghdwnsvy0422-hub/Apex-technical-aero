import argparse
import os
import shutil
import subprocess
import sys
import tempfile
import threading
import time
import zipfile
from pathlib import Path

from drive_window import GAME, Session, controls, quit_key

WINE = os.environ.get("WINE", "/usr/lib/wine/wine64")
KEPT = ["PATH", "LANG", "WGPU_BACKEND", "WGPU_DX12_COMPILER", "WINEDLLOVERRIDES", "LP_NUM_THREADS"]


class Windows(Session):
    def __init__(self, archive, options, clicked, bare):
        self.home = tempfile.TemporaryDirectory(prefix="apex windows ")
        home = Path(self.home.name)
        with zipfile.ZipFile(archive) as packed:
            packed.extractall(home / "새 폴더")
        self.folder = home / "새 폴더/Apex"
        if bare:
            shutil.rmtree(self.folder / "assets")
        display = str(100 + os.getpid() % 900)
        self.server = subprocess.Popen(["Xvfb", f":{display}", "-screen", "0", "1600x900x24", "-nolisten", "tcp", "-noreset"], stderr=subprocess.DEVNULL)
        kept = {name: os.environ[name] for name in KEPT if name in os.environ}
        self.env = {"LANG": "C.UTF-8", "WINEDEBUG": "-all", **kept, "DISPLAY": f":{display}", "HOME": str(home), "WINEPREFIX": str(home / "prefix")}
        time.sleep(1.0)
        self.manager = subprocess.Popen(["openbox"], env=self.env, stderr=subprocess.DEVNULL)
        subprocess.run([WINE, "wineboot", "-i"], env=self.env, check=True, capture_output=True, timeout=300)
        self.output, self.frame, self.count, self.held, self.window = [], {}, 0, set(), ""
        command = [WINE, "start", "/wait", "/unix", str(self.folder / "Apex.exe")] if clicked else [WINE, str(self.folder / "Apex.exe"), "--trace"]
        self.game = subprocess.Popen([*command, *options], cwd=home, env=self.env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, errors="replace")
        threading.Thread(target=self.listen, daemon=True).start()

    def settings(self):
        return next((Path(self.home.name) / "prefix/drive_c/users").glob("*/AppData/Roaming/Apex"), None)

    def record(self):
        folder = self.settings()
        return (folder / "log.txt").read_text(encoding="utf-8") if folder and (folder / "log.txt").exists() else ""

    def titles(self):
        return self.xdo("search", "--onlyvisible", "--name", ".", "getwindowname", "%@").split("\n")

    def appear(self, limit):
        self.wait(lambda: "Apex - loading" in self.titles(), 60, "the window")
        self.wait(lambda: "Apex" in self.titles(), limit, "the end of loading")
        self.window = self.xdo("search", "--onlyvisible", "--name", "^Apex$").split("\n")[0]

    def close(self):
        subprocess.run([Path(WINE).with_name("wineserver"), "-k"], env=self.env, timeout=30)
        super().close()


def clicked(session, pictures, limit):
    started = time.time()
    session.appear(limit)
    print(f"double click ok, ready in {time.time() - started:.0f} s")
    print(session.record().rstrip())
    if "graphics" not in session.record():
        raise SystemExit("the log names no graphics card")
    time.sleep(20)
    session.picture(Path(pictures) / "clicked.png")
    session.xdo("windowactivate", "--sync", session.window, "key", "Escape")


def lost(session, pictures):
    session.wait(lambda: "Apex" in session.titles(), 60, "the message box")
    time.sleep(2)
    session.window = session.xdo("search", "--onlyvisible", "--name", "^Apex$").split("\n")[0]
    session.picture(Path(pictures) / "lost.png")
    print(session.record().rstrip())


def driven(session, pictures, limit):
    session.appear(limit)
    session.wait(lambda: session.count > 0, limit, "the first frame")
    session.xdo("windowactivate", "--sync", session.window)
    print("\n".join(session.output))
    controls(session)
    before = session.frame["view"]
    session.xdo("key", "c")
    session.wait(lambda: session.frame["view"] != before, 60, "a new view")
    session.frames(3)
    session.picture(Path(pictures) / "driven.png")
    session.xdo("key", "equal")
    session.wait(lambda: session.settings() and (session.settings() / "settings.json").exists(), 30, "the settings")
    print("settings ok")
    quit_key(session)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("check", choices=["clicked", "driven", "lost"])
    parser.add_argument("--archive", default=GAME / "dist/apex-windows.zip")
    parser.add_argument("--pictures", default=".")
    parser.add_argument("--limit", type=float, default=600)
    parser.add_argument("options", nargs="*")
    found = parser.parse_args()
    session = Windows(found.archive, found.options, found.check != "driven", found.check == "lost")
    try:
        if found.check == "clicked":
            clicked(session, found.pictures, found.limit)
        elif found.check == "lost":
            lost(session, found.pictures)
        else:
            driven(session, found.pictures, found.limit)
    finally:
        session.close()


if __name__ == "__main__":
    sys.exit(main())
