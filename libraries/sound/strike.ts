import { boolean, createSound, describeSound, gp, input, instruments, node, output, sound, ui, type Plan, type Sound, type Tone, type Tools, setting, optional } from "@gemma/core";

const width = 236, height = 112, rim = 6, middle = width / 2;
const most = 16, lanes = 6, fade = 0.025, faint = 0.001, window = 1.5, pace = (middle - rim) / window;
const tones = ["#79e6bf", "#ffb45e", "#7db8ff", "#ff8f7d", "#d9b3ff", "#f2e27a"];

interface Run { readonly since: number; readonly released: number | null; readonly step: number }
interface Start { readonly at: number; readonly off: number | null; readonly gone: number | null; readonly tree: Plan | null; readonly lane: number; readonly ends?: number | null }
interface Shown { readonly since: number; readonly ends: number | null; readonly lane: number }

function tail(plan: Plan) {
  if (plan.kind === "room") return plan.duration ?? 0;
  if (plan.kind === "echo") return plan.feedback !== null && plan.feedback > 0 ? (plan.time ?? 0) * Math.ceil(Math.log(faint) / Math.log(plan.feedback)) : 0;
  return plan.kind === "filter" ? 0.1 : 0;
}

function source(plan: Exclude<Plan, { readonly from: unknown }>, key: string, { since, released, step }: Run) {
  const faded = { level: released === null ? 1 : Math.max(0, 1 - (since - released + step) / fade), ends: released === null ? Infinity : released + fade };
  if (plan.kind !== "clip") {
    const { kind, ...about } = plan;
    return { sound: createSound(kind, { ...about, key }), ...faded };
  }
  const { file, position, loop } = plan, seconds = plan.seconds ?? Infinity;
  if (loop === null) return { sound: createSound("clip", { file, position, key }), ...faded };
  const ends = !loop ? seconds : released === null ? Infinity : seconds * Math.max(1, Math.ceil(released / seconds));
  return { sound: createSound("clip", { file, loop, position: loop ? since % seconds : since, key }), level: since + step > ends ? 0 : 1, ends };
}

function build(plan: Plan, key: string, run: Run): { readonly sound: Sound; readonly ends: number } {
  if (!("from" in plan)) {
    const { sound, level, ends } = source(plan, key, run);
    return { sound: createSound("mix", { from: sound, levels: [level], key: key + "=" }), ends };
  }
  const { kind, from, ...about } = plan, parts = from.map((part, i) => build(part, key + "." + i, run)), ends = parts.map(part => part.ends);
  return {
    sound: createSound(kind, { ...about, from: parts.map(part => part.sound), key }),
    ends: tail(plan) + (kind === "product" ? Math.min(...ends) : Math.max(0, ...ends)),
  };
}

function strip(starts: readonly Shown[], name: boolean) {
  const { dim, low } = instruments, row = (height - 2 * rim) / lanes;
  return instruments.face(width, height, p => {
    p.well(0, 0, width, height);
    if (!name) return p.note("—");
    for (const { since, ends, lane } of starts) {
      const from = middle - since * pace, to = ends === null ? middle : from + ends * pace, y = rim + (lane + 0.5) * row, tone = tones[lane];
      const wave = (left: number, right: number, ink: string) => {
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

function pad(down: boolean, struck: number | null) {
  const { blend, linear, fade: pale } = gp, light = down ? 1 : struck === null ? 0 : Math.max(0, 1 - struck / 0.3) ** 2;
  const rubber = [blend("#4b5357", "#8a6237", 0.7 * light), blend("#2b3235", "#5d3f20", 0.7 * light)] as const;
  const rings = ({ draw, width: w, height: h }: Tools, x: number, y: number, ink: string) => {
    draw.rect(0, 0, w, h, { radius: 4, fill: blend("#5b3d1f", "#ffa23e", light), ...light > 0 && { shadow: { color: pale("#ffa23e", 0.7 * light), blur: 9 } } });
    draw.rect(2.5, 2.5, w - 5, h - 5, { radius: 2.5, fill: linear(...rubber) });
    draw.rect(2.5, 2.5, w - 5, 1.4, { radius: 0.7, fill: "#ffffff38" });
    for (const [r, share] of [[27, 0.45], [19.5, 0.7]]) {
      draw.circle(x, y + 1, r, { stroke: "#ffffff1c", strokeWidth: 2 });
      draw.circle(x, y, r, { stroke: blend("#14191b", "#ffb45e", light * share), strokeWidth: 2 });
    }
    draw.circle(x, y + 1, 12, { fill: "#ffffff24" });
    draw.circle(x, y, 12, { fill: ink, ...light > 0 && { shadow: { color: pale("#ffa23e", 0.6 * light), blur: 8 } } });
  };
  const tone: Tone = [...rubber, "#14191b", "#0d1112", blend("#14191b", "#ffb45e", light)];
  return instruments.springKeys([[ui.hold("startPressed"), rings, false, { tone, down }]], { width, height: 84 });
}

export default node({
  name: "Strike", accent: "#f0a35e",
  description: "Start a sound anew at every trigger, over the starts still ringing",
  tags: ["audio", "hit", "trigger", "play", "drum", "kick", "snare", "hi-hat", "clap", "percussion", "pad", "one shot", "sampler", "sample", "note", "gate", "retrigger", "overlap", "polyphony", "voices", "launch", "start"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M2 9.6q7-3.4 14 0v4q-7 3.4-14 0zM2 9.6q7 3.4 14 0M8.6 9L13.4 2"/><circle cx="13.6" cy="1.9" r=".9" fill="currentColor"/>
  </svg>`,
  types: {} as { state: { readonly starts: readonly Start[]; readonly last: number | null; readonly due: boolean }; report: { readonly starts: readonly Shown[]; readonly struck: number | null } },
  remembers: true,
  everyTick: true,
  settings: { startPressed: setting(boolean(), false) },
  inputs: {
    sound: input(sound(), null, "The sound to start."),
    start: input(optional(boolean()), null, "Starts the sound anew each time this turns on."),
  },
  outputs: { sound: output(sound(), "All starts that still ring, together.") },
  execute({ inputs, config, connected, previous, tick, simulationHz, saveState, report, rest }) {
    const step = 1 / simulationHz, held = inputs.start === true || config.startPressed, after = (at: number) => (tick - at) * step;
    const before = previous?.state ?? { starts: [], last: null, due: false };
    let { last } = before, due = held && (before.due || inputs.start === true && !previous?.inputs.start || config.startPressed && !previous?.config.startPressed);
    const struck = due && inputs.sound !== null, starts = before.starts.map((start): Start => start.off === null && (struck || !held) ? { ...start, off: tick } : start);
    if (inputs.sound) {
      const tree = describeSound(inputs.sound);
      if (struck) {
        const taken = new Set(starts.map(start => start.lane)), free = Array.from({ length: lanes }, (_, i) => i).find(i => !taken.has(i));
        starts.push({ at: tick, off: null, gone: null, tree, lane: free ?? (starts[starts.length - 1].lane + 1) % lanes });
        [last, due] = [tick, false];
      } else if (starts.at(-1)?.tree) starts[starts.length - 1] = { ...starts[starts.length - 1], tree };
    }
    const ringing = starts.filter(start => start.tree && start.gone === null);
    const old = new Set(ringing.slice(0, Math.max(0, ringing.length - most)));
    const sounds: Sound[] = [], levels: number[] = [], shown: Shown[] = [], next: Start[] = [];
    for (let start of starts) {
      if (old.has(start)) start = { ...start, gone: tick };
      const since = after(start.at);
      if (start.tree) {
        const { sound, ends } = build(start.tree, String(start.at), { since, released: start.off === null ? null : (start.off - start.at) * step, step });
        const gone = start.gone === null ? null : after(start.gone), level = gone === null ? 1 : Math.max(0, 1 - (gone + step) / fade);
        if (since > ends || gone !== null && gone >= fade) start = { ...start, tree: null, ends: Math.min(ends, since) };
        else {
          sounds.push(sound);
          levels.push(level);
          start = { ...start, ends: ends === Infinity ? null : ends };
        }
      }
      if (!start.tree && since - (start.ends ?? 0) > window) continue;
      next.push(start);
      shown.push({ since, ends: start.ends ?? null, lane: start.lane });
    }
    saveState({ starts: next, last, due });
    report({ starts: shown, struck: last === null ? null : after(last) });
    if (!next.length && !due && (last === null || after(last) > window)) rest();
    return { sound: connected.includes("sound") || sounds.length ? createSound("mix", { from: sounds, levels, key: "all" }) : null };
  },
  display({ ports, config, report }) {
    const down = config.startPressed || ports.start.value === true;
    return [
      instruments.mount(ui.fixed(width, height, strip(report?.starts ?? [], ports.sound.connected)), { sound: height / 2 }, { sound: height / 2 }),
      ui.ports(pad(down, report?.struck ?? null), { input: "start" }),
    ];
  },
});
