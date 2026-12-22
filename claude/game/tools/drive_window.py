import argparse
import json
import os
import re
import signal
import subprocess
import sys
import tempfile
import threading
import time
from pathlib import Path

GAME = Path(__file__).resolve().parent.parent
FIELDS = re.compile(r"(\w+)=(\S+)")
SLACK = 0.12
PACE = 0.7


class Session:
    def __init__(self, options, size):
        read, write = os.pipe()
        self.server = subprocess.Popen(
            ["Xvfb", "-displayfd", str(write), "-screen", "0", "1600x900x24", "-nolisten", "tcp"],
            pass_fds=[write], stderr=subprocess.DEVNULL)
        os.close(write)
        display = os.read(read, 16).decode().strip()
        os.close(read)
        self.home = tempfile.TemporaryDirectory()
        self.env = {**os.environ, "DISPLAY": f":{display}", "APEX_HOME": self.home.name}
        self.script = Path(self.home.name) / "pads"
        os.mkfifo(self.script)
        self.manager = subprocess.Popen(["openbox"], env=self.env, stderr=subprocess.DEVNULL)
        time.sleep(0.5)
        self.output = []
        self.frame = {}
        self.count = 0
        binary = os.environ.get("APEX_BINARY", GAME / "target/debug/apex")
        self.game = subprocess.Popen(
            [binary, "--trace", f"--size={size}", f"--pads={self.script}", *options], cwd=GAME, env=self.env,
            stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
        threading.Thread(target=self.listen, daemon=True).start()
        self.held = set()
        self.window = ""
        self.feed = open(self.script, "w", buffering=1)

    def open(self):
        def found():
            self.window = self.xdo("search", "--onlyvisible", "--name", "^Apex").split("\n")[0]
            return self.window
        self.wait(found, 30, "the window")
        self.wait(lambda: self.count > 0, 240, "the first frame")
        self.xdo("windowactivate", "--sync", self.window)

    def listen(self):
        for line in self.game.stdout:
            if line.startswith("frame "):
                self.frame = dict(FIELDS.findall(line))
                self.count += 1
            else:
                self.output.append(line.rstrip())

    def xdo(self, *command):
        done = subprocess.run(["xdotool", *map(str, command)], env=self.env, capture_output=True, text=True, timeout=30)
        return done.stdout

    def wait(self, ready, seconds, what):
        until = time.time() + seconds
        while time.time() < until:
            if self.game.poll() is not None:
                raise SystemExit(f"the game stopped while waiting for {what}: {self.output}")
            if ready():
                return
            time.sleep(0.01)
        raise SystemExit(f"timed out waiting for {what}: {self.frame} {self.output}")

    def frames(self, number, seconds=60):
        goal = self.count + number
        self.wait(lambda: self.count >= goal, seconds, f"{number} frames")

    def send(self, kind, **fields):
        self.feed.write(json.dumps({kind: fields}) + "\n")

    def axis(self, device, code, value, part="Other"):
        self.send("Axis", device=device, code=code, value=round(value, 4), part=part)

    def hold(self, wanted):
        changes = []
        for key in self.held - wanted:
            changes += ["keyup", key]
        for key in wanted - self.held:
            changes += ["keydown", key]
        if changes:
            self.xdo(*changes)
        self.held = set(wanted)

    def pair(self, name):
        return tuple(float(v) for v in self.frame[name].split("/"))

    def picture(self, path):
        subprocess.run(["import", "-window", self.window, str(path)], env=self.env, check=True)

    def close(self):
        for process in [self.game, self.manager, self.server]:
            if process.poll() is None:
                process.terminate()
                process.wait(10)


def lap(session, limit):
    seen = 0
    first = session.count
    started = shown = time.time()
    while float(session.frame["last"]) == 0.0:
        if time.time() - started > limit:
            raise SystemExit(f"no clean lap in {limit} s: {session.frame}")
        session.wait(lambda: session.count > seen, 30, "a frame")
        seen = session.count
        if time.time() - shown > 15:
            shown = time.time()
            print(*(f"{k}={session.frame[k]}" for k in ["time", "lap", "s", "d", "kph"]), flush=True)
        wanted = set()
        speed, pace = float(session.frame["kph"]), float(session.frame["pace"]) * PACE
        if speed < pace - 4:
            wanted.add("w")
        elif speed > pace + 6:
            wanted.add("s")
        held, target = session.pair("steer")
        if target > held + SLACK:
            wanted.add("d")
        elif target < held - SLACK:
            wanted.add("a")
        session.hold(wanted)
    session.hold(set())
    return float(session.frame["last"]), (session.count - first) / (time.time() - started)


def controls(session):
    session.frames(3)
    if session.pair("throttle")[0] != 0.0:
        raise SystemExit("the car moves without any key")
    for keys, name, sign in [("w", "throttle", 1), ("Up", "throttle", 1), ("s", "brake", 1), ("Down", "brake", 1),
                             ("a", "steer", -1), ("Left", "steer", -1), ("d", "steer", 1), ("Right", "steer", 1)]:
        session.hold({keys})
        session.wait(lambda: session.pair(name)[0] * sign > 0.9, 30, f"{keys} to reach {name}")
        session.hold(set())
        session.wait(lambda: session.pair(name)[0] == 0.0, 30, f"{name} to return")
    print("keys ok")
    session.hold({"w"})
    session.wait(lambda: float(session.frame["kph"]) > 60, 60, "speed")
    session.xdo("key", "r")
    session.wait(lambda: float(session.frame["kph"]) < 25, 30, "the reset")
    print("reset ok")
    session.hold(set())


def views(session, pictures):
    first = session.frame["view"]
    seen = []
    for _ in range(4):
        before = session.frame["view"]
        session.xdo("key", "c")
        session.wait(lambda: session.frame["view"] != before, 30, "a new view")
        session.frames(3)
        seen.append(session.frame["view"])
        if pictures:
            session.picture(Path(pictures) / f"view_{seen[-1].lower()}.png")
    if len(set(seen)) != 4 or seen[-1] != first:
        raise SystemExit(f"views do not cycle: {seen}")
    print("views ok", seen)
    skies = [session.frame["sky"]]
    for _ in range(3):
        before = session.frame["sky"]
        session.xdo("key", "t")
        session.wait(lambda: session.frame["sky"] != before, 60, "a new time of day")
        session.frames(2)
        skies.append(session.frame["sky"])
    if len(set(skies)) != 3 or skies[-1] != skies[0]:
        raise SystemExit(f"times of day do not cycle: {skies}")
    print("times ok", skies)


def sizes(session):
    for size in ["480x270", "1000x300", "320x600", "640x360"]:
        width, height = size.split("x")
        session.xdo("windowsize", session.window, width, height)
        session.wait(lambda: session.frame["size"] == size, 60, f"size {size}")
        session.frames(2)
    session.xdo("windowminimize", session.window)
    time.sleep(1.5)
    paused, clock = session.count, session.frame["time"]
    time.sleep(2)
    if session.count > paused + 1:
        raise SystemExit("the game keeps drawing while minimised")
    session.xdo("windowactivate", "--sync", session.window)
    session.frames(3)
    if float(session.frame["time"]) - float(clock) > 1.5:
        raise SystemExit("time passed while minimised")
    print("sizes and minimise ok")


def sweep(session, code, start, end, step):
    for k in range(13):
        session.axis(1, code, start + (end - start) * k / 12)
        time.sleep(0.02)
    session.wait(lambda: int(session.frame["setup"]) != step, 30, f"setup step {step} to finish")


def pads(session, pictures):
    def picture(name):
        if pictures:
            session.frames(3)
            session.picture(Path(pictures) / f"pads_{name}.png")

    session.send("Connected", device=1, key="wheel", name="Some Wheel", standard=False)
    picture("unknown")
    session.frames(3)
    session.xdo("key", "F2")
    session.wait(lambda: session.frame["setup"] == "1", 20, "the setup")
    clock = session.frame["time"]
    picture("setup")
    for step, (code, start, end) in enumerate([(0, 0.01, -0.2), (0, -0.2, 0), (5, 1, -1), (5, -1, 1), (6, 1, -1), (6, -1, 1)], 1):
        sweep(session, code, start, end, step)
    session.send("Button", device=1, code=40, down=True, part="Other")
    session.wait(lambda: session.frame["setup"] == "8", 20, "the view button")
    session.xdo("key", "Return")
    session.wait(lambda: session.frame["setup"] == "0", 20, "the end of the setup")
    if float(session.frame["time"]) - float(clock) > 1:
        raise SystemExit("the car kept moving during the setup")
    if not (Path(session.home.name) / "controller.json").exists():
        raise SystemExit("the binding was not saved")
    print("wheel setup ok")
    session.axis(1, 5, -1)
    session.wait(lambda: session.frame["device"] == "Wheel" and float(session.frame["kph"]) > 40, 30, "the wheel to drive")
    session.send("Disconnected", device=1)
    session.wait(lambda: session.pair("throttle")[0] == 0, 20, "the unplugged pedal to let go")
    picture("unplugged")
    session.hold({"w"})
    session.wait(lambda: session.frame["device"] == "Keys" and session.pair("throttle")[0] == 1, 20, "the keyboard to take over")
    session.hold(set())
    print("unplug ok")
    session.xdo("key", "r")
    session.send("Connected", device=2, key="", name="Some Pad", standard=True)
    view = session.frame["view"]
    session.send("Button", device=2, code=9, down=True, part="View")
    session.wait(lambda: session.frame["view"] != view, 20, "the pad to change the view")
    furthest = seen = 0
    until = time.time() + 40
    while not 800 < float(session.frame["s"]) < 1500:
        if time.time() > until:
            raise SystemExit(f"the pad did not get far: {session.frame}")
        session.wait(lambda: session.count > seen, 20, "a frame")
        seen = session.count
        furthest = max(furthest, abs(float(session.frame["d"])))
        steer = session.pair("steer")[1]
        shaped = (0.15 + 0.85 * abs(steer) ** (1 / 1.7)) * (1 if steer > 0 else -1)
        session.axis(2, 0, shaped, "Steer")
        session.axis(2, 1, session.pair("throttle")[1], "Throttle")
        session.axis(2, 2, session.pair("brake")[1], "Brake")
    print(f"pad ok at {session.frame['kph']} km/h, widest {furthest:.1f} m")


def race(session):
    session.frames(2)
    place, level = session.frame["place"], float(session.frame["level"])
    session.hold({"w"})
    session.frames(2)
    if float(session.frame["kph"]) > 3 or session.frame["phase"] != "Grid":
        raise SystemExit(f"the car left before the lights: {session.frame}")
    session.hold(set())
    session.xdo("key", "equal")
    session.wait(lambda: float(session.frame["level"]) == level + 5, 20, "a harder level")
    session.xdo("key", "minus")
    session.wait(lambda: float(session.frame["level"]) == level, 20, "an easier level")
    if json.loads((Path(session.home.name) / "settings.json").read_text())["level"] != level:
        raise SystemExit("the level was not saved")
    print("level keys ok", level)
    session.wait(lambda: session.frame["phase"] == "Green", 60, "the lights to go out")
    session.wait(lambda: float(session.frame["leader"]) > 150, 90, "the rivals to drive away")
    print(f"race ok, started {place}, leader at {session.frame['leader']} m")
    session.xdo("key", "n")
    session.wait(lambda: session.frame["phase"] == "Grid", 20, "a new race")
    print("new race ok")


def quit_key(session):
    session.xdo("key", "Escape")
    if session.game.wait(20) != 0:
        raise SystemExit(f"bad exit code {session.game.returncode}: {session.output}")
    print("quit ok")


def main():
    signal.signal(signal.SIGTERM, lambda *_: sys.exit("stopped"))
    parser = argparse.ArgumentParser()
    parser.add_argument("check", choices=["controls", "views", "sizes", "lap", "pads", "device", "race"])
    parser.add_argument("--pictures")
    parser.add_argument("--size", default="320x180")
    parser.add_argument("--limit", type=float, default=560)
    found = parser.parse_args()
    options = ["--quality=" + ("low" if found.check == "views" else "draft")] + (["--drop-device=1.5"] if found.check == "device" else [])
    options += ["--cars=8", "--laps=1"] if found.check == "race" else ["--cars=1"]
    session = Session(options, found.size)
    try:
        session.open()
        if found.check == "controls":
            controls(session)
        elif found.check == "views":
            views(session, found.pictures)
        elif found.check == "pads":
            pads(session, found.pictures)
        elif found.check == "sizes":
            sizes(session)
        elif found.check == "race":
            race(session)
        elif found.check == "lap":
            time_taken, rate = lap(session, found.limit)
            print(f"lap ok {time_taken:.3f} s at {rate:.1f} fps")
        else:
            session.wait(lambda: any("reopening" in line for line in session.output), 60, "the device to drop")
            session.frames(5, 240)
            print("device recovery ok")
        if found.pictures:
            session.picture(Path(found.pictures) / f"{found.check}.png")
        quit_key(session)
    finally:
        session.close()


if __name__ == "__main__":
    sys.exit(main())
