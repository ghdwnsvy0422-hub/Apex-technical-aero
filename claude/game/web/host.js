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
const HEAVY = 1e6;
const CAR = /cockpit|wheel|phone_simpler/;
const spent = new Set();

const fetched = async (name) => {
  const answer = await fetch(`${name}.gz`);
  if (!answer.ok) throw new Error(`${name}: ${answer.status}`);
  held.set(name, new Uint8Array(await answer.arrayBuffer()));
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
  waiting: () => coming.size > 0 || apexCard.busy(),
  settle: () => {
    spent.forEach((name) => held.delete(name));
    apexCard.settle();
  },
  again: (whole) => [...spent].filter((name) => whole || !CAR.test(name)).forEach((name) => {
    spent.delete(name);
    apexFiles.ask(name);
  }),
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
    else if (data && sizes.get(name) > HEAVY && /^assets\/(cache|people|leaves)/.test(name)) {
      spent.add(name);
    }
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

const PATIENCE = 120000;
globalThis.apexCard = {
  left: 0,
  made: 0,
  busy: () => apexCard.left > 0,
  hold: (work) => {
    let open = true;
    const close = () => {
      if (open) apexCard.left--;
      open = false;
    };
    apexCard.left++;
    setTimeout(close, PATIENCE);
    work.then(close, close);
  },
  settle: () => apexCard.device && apexCard.hold(apexCard.device.queue.onSubmittedWorkDone()),
};
if (globalThis.GPUAdapter) {
  const ask = GPUAdapter.prototype.requestDevice;
  GPUAdapter.prototype.requestDevice = async function (...wish) {
    const device = await ask.apply(this, wish);
    apexCard.device = device;
    device.lost.then(({ reason, message }) => apexPage.say(`graphics lost ${reason} ${message}`));
    device.addEventListener("uncapturederror", ({ error }) => apexPage.say(`graphics error ${error.message.slice(0, 300)}`));
    return device;
  };
  const build = GPUDevice.prototype.createRenderPipeline;
  GPUDevice.prototype.createRenderPipeline = function (recipe) {
    this.pushErrorScope("validation");
    const pipeline = build.call(this, recipe);
    apexCard.hold(this.popErrorScope().then((error) => {
      apexCard.made++;
      if (error) apexPage.say(`shader ${recipe.vertex?.entryPoint} ${recipe.fragment?.entryPoint} ${error.message.slice(0, 300)}`);
    }));
    return pipeline;
  };
}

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

const TRAIL = "apex/trail";
const before = localStorage.getItem(TRAIL);
const asked = new URLSearchParams(location.search);
globalThis.apexPage = {
  said: [],
  touch: () => navigator.maxTouchPoints > 0 && matchMedia("(pointer: coarse)").matches,
  option: (name) => asked.get(name) ?? undefined,
  say: (line) => {
    apexPage.said.push(line);
    apexPage.since = performance.now();
    if (line.startsWith("loaded")) localStorage.removeItem(TRAIL);
    else if (/^(stage|loading|graphics|start)/.test(line)) localStorage.setItem(TRAIL, line);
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

addEventListener("DOMContentLoaded", () => {
  const note = document.getElementById("note");
  setInterval(() => {
    const { said, memory } = apexPage;
    const ready = said.findLastIndex((line) => line.startsWith("loaded"));
    const begun = said.findLastIndex((line) => line.startsWith("loading"));
    note.hidden = said.length > 0 && ready >= begun && begun >= 0;
    if (note.hidden) return;
    const line = said.findLast((line) => !line.startsWith("shader ")) ?? "";
    const seconds = Math.round((performance.now() - (apexPage.since ?? 0)) / 1000);
    note.textContent = [
      `${line} (${seconds} s)`,
      `shaders ${apexCard.made}, waiting ${apexCard.left}, downloading ${coming.size}, files ${held.size}, memory ${Math.round((memory?.() ?? 0) / 1e6)} MB`,
      before ? `last time stopped at: ${before}` : "",
    ].join("\n");
  }, 250);
});
