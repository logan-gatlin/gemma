import { boolean, createSound, describeSound, gp, input, instruments, output, sound, ui } from "@gemma/core";

const width = 236, height = 112, plate = 84, rim = 6, middle = width / 2;
const most = 16, lanes = 6, fade = 0.025, faint = 0.001, window = 1.5, pace = (middle - rim) / window;
const tones = ["#79e6bf", "#ffb45e", "#7db8ff", "#ff8f7d", "#d9b3ff", "#f2e27a"];

function tail(kind, { time, feedback, decay }) {
  if (kind === "room") return decay ?? 0;
  if (kind === "echo") return feedback > 0 ? (time ?? 0) * Math.ceil(Math.log(faint) / Math.log(feedback)) : 0;
  return kind === "filter" ? 0.1 : 0;
}

function source(kind, { seconds, loop, ...rest }, { since, released, step }) {
  if (kind !== "clip" || loop === null) {
    const level = released === null ? 1 : Math.max(0, 1 - (since - released + step) / fade);
    return { rest, level, ends: released === null ? Infinity : released + fade };
  }
  const ends = !loop ? seconds : released === null ? Infinity : seconds * Math.max(1, Math.ceil(released / seconds));
  return { rest: { ...rest, loop, position: loop ? since % seconds : since }, level: since + step > ends ? 0 : 1, ends };
}

function build({ kind, from, ...about }, key, run) {
  if (!from) {
    const { rest, level, ends } = source(kind, about, run);
    return { sound: createSound("mix", { from: createSound(kind, { ...rest, key }), levels: [level], key: key + "=" }), ends };
  }
  const parts = from.map((part, i) => build(part, key + "." + i, run)), ends = parts.map(part => part.ends);
  return {
    sound: createSound(kind, { ...about, from: parts.map(part => part.sound), key }),
    ends: tail(kind, about) + (kind === "product" ? Math.min(...ends) : Math.max(0, ...ends)),
  };
}

function strip(starts, name) {
  const { dim, low } = instruments, row = (height - 2 * rim) / lanes;
  return instruments.face(width, height, p => {
    p.well(0, 0, width, height);
    if (!name) return p.note("—");
    for (const { since, ends, lane } of starts) {
      const from = middle - since * pace, to = ends === null ? middle : from + ends * pace, y = rim + (lane + 0.5) * row, tone = tones[lane];
      const wave = (left, right, ink) => {
        let line = "";
        for (let x = Math.max(rim, left); x < Math.min(width - rim, right); x += 1.5) {
          const t = (x - from) / pace, loud = (ends === null ? 0.7 : 0.25 + 0.75 * Math.exp(-2.5 * t / ends)) * Math.min(1, 0.4 + 25 * t);
          const size = Math.max(0.4, 0.46 * row * loud * (0.62 + 0.38 * Math.sin(41 * t + lane) * Math.sin(17.3 * t)));
          line += `M${x.toFixed(1)} ${(y - size).toFixed(1)}v${(2 * size).toFixed(1)}`;
        }
        if (line) p.path(line, ink, 1);
      };
      wave(from, Math.min(middle, to), tone);
      wave(middle, to, tone + "50");
      if (from > rim) p.line(from, y - 0.46 * row, from, y + 0.46 * row, tone, 2);
    }
    p.line(middle, 6, middle, height - 6, starts.length ? "#f3f8ef" : dim, 1.4);
    p.path(`M${middle - 4} 4h8l-4 5z`, low, 1, low);
  });
}

function pad(down, struck) {
  const { linear, blend, fade: pale } = gp, light = down ? 1 : struck === null ? 0 : Math.max(0, 1 - struck / 0.3) ** 2, y = down ? 5 : 3;
  const glow = blend("#5b3d1f", "#ffa23e", light);
  return instruments.face(width, plate, ({ draw }) => {
    draw.rect(0, 0, width, plate, { radius: 9, fill: linear("#727b7e", "#ffffff") });
    draw.rect(1, 1, width - 2, plate - 2, { radius: 8, fill: "#15191b" });
    draw.rect(4, y, width - 8, plate - 8, { radius: 6, fill: glow, ...light > 0 && { shadow: { color: pale("#ffa23e", 0.7 * light), blur: 9 } } });
    draw.rect(6.5, y + 2.5, width - 13, plate - 13, { radius: 4.5, fill: linear(blend("#4b5357", "#8a6237", 0.7 * light), blend("#2b3235", "#5d3f20", 0.7 * light)) });
    const heart = y + (plate - 8) / 2, ink = blend("#14191b", "#ffb45e", light);
    for (const [r, share] of [[29, 0.45], [21, 0.7]]) {
      draw.circle(middle, heart + 1, r, { stroke: "#ffffff1c", strokeWidth: 2 });
      draw.circle(middle, heart, r, { stroke: blend("#14191b", "#ffb45e", light * share), strokeWidth: 2 });
    }
    draw.circle(middle, heart + 1, 12.5, { fill: "#ffffff24" });
    draw.circle(middle, heart, 12.5, { fill: ink, ...light > 0 && { shadow: { color: pale("#ffa23e", 0.6 * light), blur: 8 } } });
    draw.rect(6.5, y + 2.5, width - 13, 1.4, { radius: 0.7, fill: "#ffffff38" });
  });
}

export default {
  name: "Strike", accent: "#f0a35e",
  description: "Start a sound anew at every trigger, over the starts still ringing",
  tags: ["audio", "trigger", "play", "hit", "drum", "pad", "one shot", "sampler", "sample", "note", "gate", "retrigger", "overlap", "polyphony", "voices", "launch", "start"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M2 9.6q7-3.4 14 0v4q-7 3.4-14 0zM2 9.6q7 3.4 14 0M8.6 9L13.4 2"/><circle cx="13.6" cy="1.9" r=".9" fill="currentColor"/>
  </svg>`,
  stateful: true,
  config: { startPressed: false },
  inputs: {
    sound: input(sound(), null, "The sound to start."),
    start: input(boolean(), null, "Starts the sound anew each time this turns on.", { role: "optional" }),
  },
  outputs: { sound: output(sound(), "All starts that still ring, together.") },
  execute({ inputs, config, connected, previous, tick, simulationHz, saveState, report, rest }) {
    const step = 1 / simulationHz, held = inputs.start || config.startPressed, after = at => at === null ? null : (tick - at) * step;
    let { starts, last, due } = previous?.state ?? { starts: [], last: null, due: false };
    due = !!held && (due || inputs.start && !previous?.inputs.start || config.startPressed && !previous?.config.startPressed);
    const struck = due && inputs.sound !== null;
    starts = starts.map(start => start.off === null && (struck || !held) ? { ...start, off: tick } : start);
    if (inputs.sound) {
      const tree = describeSound(inputs.sound);
      if (struck) {
        const taken = new Set(starts.map(start => start.lane)), free = Array.from({ length: lanes }, (_, i) => i).find(i => !taken.has(i));
        starts.push({ at: tick, off: null, gone: null, tree, lane: free ?? (starts.at(-1).lane + 1) % lanes });
        [last, due] = [tick, false];
      } else if (starts.at(-1)?.tree) starts[starts.length - 1] = { ...starts.at(-1), tree };
    }
    const ringing = starts.filter(start => start.tree && start.gone === null);
    const old = new Set(ringing.slice(0, Math.max(0, ringing.length - most)));
    const sounds = [], levels = [], shown = [], next = [];
    for (let start of starts) {
      if (old.has(start)) start = { ...start, gone: tick };
      const since = after(start.at);
      if (start.tree) {
        const { sound, ends } = build(start.tree, String(start.at), { since, released: start.off === null ? null : (start.off - start.at) * step, step });
        const gone = after(start.gone), level = gone === null ? 1 : Math.max(0, 1 - (gone + step) / fade);
        if (since > ends || gone !== null && gone >= fade) start = { ...start, tree: null, ends: Math.min(ends, since) };
        else {
          sounds.push(sound);
          levels.push(level);
          start = { ...start, ends: ends === Infinity ? null : ends };
        }
      }
      if (!start.tree && since - start.ends > window) continue;
      next.push(start);
      shown.push({ since, ends: start.ends, lane: start.lane });
    }
    saveState({ starts: next, last, due });
    report({ starts: shown, struck: after(last) });
    if (!next.length && !due && (last === null || after(last) > window)) rest();
    return { sound: connected.includes("sound") || sounds.length ? createSound("mix", { from: sounds, levels, key: "all" }) : null };
  },
  display({ ports, config, report }) {
    const down = config.startPressed || ports.start.value === true;
    return [
      instruments.mount(ui.fixed(width, height, strip(report?.starts ?? [], ports.sound.connected)), { sound: height / 2 }, { sound: height / 2 }),
      ui.ports(ui.fixed(width, plate, pad(down, report?.struck ?? null).onPress(ui.hold("startPressed"))), { input: "start" }),
    ];
  },
};
