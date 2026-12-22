import argparse
import os
import re
import signal
import subprocess
import sys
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
        self.env = {**os.environ, "DISPLAY": f":{display}"}
        self.manager = subprocess.Popen(["openbox"], env=self.env, stderr=subprocess.DEVNULL)
        time.sleep(0.5)
        self.output = []
        self.frame = {}
        self.count = 0
        binary = os.environ.get("APEX_BINARY", GAME / "target/debug/apex")
        self.game = subprocess.Popen(
            [binary, "--trace", f"--size={size}", *options], cwd=GAME, env=self.env,
            stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
        threading.Thread(target=self.listen, daemon=True).start()
        self.held = set()
        self.window = ""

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


def quit_key(session):
    session.xdo("key", "Escape")
    if session.game.wait(20) != 0:
        raise SystemExit(f"bad exit code {session.game.returncode}: {session.output}")
    print("quit ok")


def main():
    signal.signal(signal.SIGTERM, lambda *_: sys.exit("stopped"))
    parser = argparse.ArgumentParser()
    parser.add_argument("check", choices=["controls", "views", "sizes", "lap", "device"])
    parser.add_argument("--pictures")
    parser.add_argument("--size", default="320x180")
    parser.add_argument("--limit", type=float, default=560)
    found = parser.parse_args()
    options = ["--quality=" + ("low" if found.check == "views" else "draft")] + (["--drop-device=1.5"] if found.check == "device" else [])
    session = Session(options, found.size)
    try:
        session.open()
        if found.check == "controls":
            controls(session)
        elif found.check == "views":
            views(session, found.pictures)
        elif found.check == "sizes":
            sizes(session)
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
