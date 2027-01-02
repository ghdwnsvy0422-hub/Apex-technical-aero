const held = new Map();
const KEPT = "apex/";
const SAVED = "settings/";

const packed = (data) => {
  let text = "";
  for (let at = 0; at < data.length; at += 32768) text += String.fromCharCode(...data.subarray(at, at + 32768));
  return btoa(text);
};
const unpacked = (text) => Uint8Array.from(atob(text), (letter) => letter.charCodeAt(0));

const sizes = new Map();
const coming = new Set();
const ONCE = "assets/circuits/";

const fetched = async (name) => {
  const answer = await fetch(`${name}.gz`);
  if (!answer.ok) throw new Error(`${name}: ${answer.status}`);
  const body = answer.headers.get("content-encoding") === "gzip" ? answer.body : answer.body.pipeThrough(new DecompressionStream("gzip"));
  held.set(name, new Uint8Array(await new Response(body).arrayBuffer()));
};

globalThis.apexFiles = {
  known: (list) => list.forEach(([name, size]) => sizes.set(name, size)),
  fetched,
  ask: (name) => {
    if (!sizes.has(name) || held.has(name) || coming.has(name)) return;
    coming.add(name);
    fetched(name)
      .catch((reason) => console.error(String(reason)))
      .finally(() => coming.delete(name));
  },
  waiting: () => coming.size > 0,
  missing: [],
  has: (name) => (name.startsWith(SAVED) ? localStorage.getItem(KEPT + name) !== null : held.has(name)),
  read: (name) => {
    if (name.startsWith(SAVED)) {
      const text = localStorage.getItem(KEPT + name);
      return text === null ? undefined : unpacked(text);
    }
    const data = held.get(name);
    if (!data) {
      apexFiles.missing.push(name);
      console.warn(`no file ${name}`);
    }
    if (name.startsWith(ONCE)) held.delete(name);
    return data;
  },
  write: (name, data) => {
    if (!name.startsWith(SAVED)) return true;
    try {
      localStorage.setItem(KEPT + name, packed(data));
      return true;
    } catch {
      return false;
    }
  },
  remove: (name) => (name.startsWith(SAVED) ? localStorage.removeItem(KEPT + name) : held.delete(name)),
};

const AHEAD = 0.07;
const PROGRAM = `
registerProcessor("apex", class extends AudioWorkletProcessor {
  constructor() {
    super();
    this.parts = [];
    this.at = 0;
    this.waiting = 0;
    this.port.onmessage = ({ data }) => {
      this.parts.push(data);
      this.waiting += data.length / 2;
    };
  }
  process(_, [[left, right]]) {
    for (let k = 0; k < left.length && this.parts.length; k++) {
      const part = this.parts[0];
      left[k] = part[this.at];
      if (right) right[k] = part[this.at + 1];
      this.at += 2;
      this.waiting--;
      if (this.at >= part.length) {
        this.parts.shift();
        this.at = 0;
      }
    }
    this.port.postMessage(this.waiting);
    return true;
  }
});`;

let sound;
let speaker;
let waiting = 0;

const wake = async () => {
  if (sound) {
    if (sound.state !== "running") sound.resume();
    return;
  }
  sound = new AudioContext({ latencyHint: "interactive" });
  sound.resume();
  await sound.audioWorklet.addModule(URL.createObjectURL(new Blob([PROGRAM], { type: "text/javascript" })));
  speaker = new AudioWorkletNode(sound, "apex", { numberOfInputs: 0, outputChannelCount: [2] });
  speaker.port.onmessage = ({ data }) => (waiting = data);
  speaker.connect(sound.destination);
};
for (const touch of ["pointerup", "touchend", "keydown"]) addEventListener(touch, wake, { passive: true });

globalThis.apexSound = {
  rate: () => sound.sampleRate,
  wanted: () => (speaker && sound.state === "running" ? Math.max(0, Math.floor(sound.sampleRate * AHEAD - waiting)) : 0),
  push: (frames) => {
    const own = frames.slice();
    waiting += own.length / 2;
    speaker.port.postMessage(own, [own.buffer]);
  },
};

const asked = new URLSearchParams(location.search);
globalThis.apexPage = {
  said: [],
  touch: () => navigator.maxTouchPoints > 0 && matchMedia("(pointer: coarse)").matches,
  option: (name) => asked.get(name) ?? undefined,
  say: (line) => {
    apexPage.said.push(line);
    console.log(line);
  },
  fail: (reason) => {
    console.error(reason);
    if (apexPage.failed) return;
    apexPage.failed = true;
    const box = document.getElementById("trouble");
    box.textContent = `게임을 계속할 수 없습니다.\n\n${reason}`;
    box.hidden = false;
  },
};
