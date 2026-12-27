import { boolean, createSound, describeSound, gp, input, node, output, sound, type Plan, type Sound, setting, optional, delta, typeOf } from "@gemma/core";
import { canvas, plate } from "@gemma/ui";

const width = 236, height = 112, rim = 6, middle = width / 2;
const most = 16, lanes = 6, fade = 0.025, faint = 0.001, window = 1.5, near = 1e-6, pace = (middle - rim) / window;
const tones = ["#79e6bf", "#ffb45e", "#7db8ff", "#ff8f7d", "#d9b3ff", "#f2e27a"];

interface Run { readonly since: number; readonly released: number | null; readonly step: number }
interface Start { readonly at: number; readonly off: number | null; readonly gone: number | null; readonly tree: Plan | null; readonly lane: number; readonly ends?: number | null }
interface Known { readonly start?: boolean | null; readonly startPressed?: boolean; readonly starts?: readonly Start[]; readonly last?: number | null; readonly due?: boolean }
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
  return { sound: createSound("clip", { file, loop, position: loop ? since % seconds : since, key }), level: since + step > ends + near ? 0 : 1, ends };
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

function strip(starts: readonly Shown[], connected: boolean) {
  const row = (height - 2 * rim) / lanes;
  return canvas(width, height, p => {
    p.rect(0, 0, width, height, "glass");
    if (!connected) return void p.show(null, 0, 0, width, height);
    for (const { since, ends, lane } of starts) {
      const from = middle - since * pace, to = ends === null ? middle : from + ends * pace, y = rim + (lane + 0.5) * row, tone = tones[lane];
      const bar = (left: number, right: number, opacity: number) => {
        const x = Math.max(rim, left), end = Math.min(width - rim, right);
        if (x < end) p.rect(x, y - 3, end - x, 6, { fill: tone, opacity, radius: 1 });
      };
      bar(from, Math.min(middle, to), 1);
      bar(middle, to, 0.35);
      if (from > rim) p.path([[from, y - 6], [from, y + 6]], { stroke: tone, width: 2 });
    }
    p.path([[middle, 6], [middle, height - 6]], { stroke: starts.length ? "bright" : "faint", width: 1.4 });
    p.path(`M${middle - 4} 4h8l-4 5z`, "quiet");
  }).ports({ input: "sound", output: "sound" });
}

function pad(down: boolean, struck: number | null) {
  const light = down ? 1 : struck === null ? 0 : Math.max(0, 1 - struck / 0.3) ** 2;
  return canvas(width, 84, p => {
    const ink = gp.blend("#14191b", "#ffb45e", light), y = down ? 44 : 41;
    p.rect(0, 0, width, 84, "hole");
    p.rect(3, down ? 5 : 2, width - 6, 76, { radius: 4, fill: ["#4b5357", "#2b3235"], stroke: ink, width: 2, lift: down ? 1 : 4 });
    for (const r of [27, 19.5]) {
      p.circle(middle, y + 1, r, { stroke: "#ffffff1c", width: 2 });
      p.circle(middle, y, r, { stroke: ink, width: 2 });
    }
    p.circle(middle, y, 12, { fill: ink, glow: 9 * light });
  }).cursor("pointer").onDrag({ startPressed: ({ held }) => held }).ports({ input: "start" });
}

export default node({
  name: "Strike", accent: "#f0a35e",
  description: "Start a sound anew at every trigger, over the starts still ringing",
  tags: ["audio", "hit", "trigger", "play", "drum", "kick", "snare", "hi-hat", "clap", "percussion", "pad", "one shot", "sampler", "sample", "note", "gate", "retrigger", "overlap", "polyphony", "voices", "launch", "start"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M2 9.6q7-3.4 14 0v4q-7 3.4-14 0zM2 9.6q7 3.4 14 0M8.6 9L13.4 2"/><circle cx="13.6" cy="1.9" r=".9" fill="currentColor"/>
  </svg>`,
  settings: { startPressed: setting(boolean(), false) },
  inputs: {
    sound: input(sound(), null, "The sound to start."),
    start: input(optional(boolean()), null, "Starts the sound anew each time this turns on."),
  },
  outputs: { sound: output(sound(), "All starts that still ring, together.") },
  execute({ sound, start, startPressed }, { start: started, startPressed: pressed, starts: old = [], last: past = null, due: waits = false }: Known) {
    const held = start === true || startPressed, wanted = held && (waits || start === true && !started || startPressed && !pressed), struck = wanted && sound !== null;
    const busy = struck || old.length > 0 || past !== null, now = busy ? performance.now() / 1000 : 0, step = busy ? delta() : 0;
    const last = struck ? now : past !== null && now - past > window ? null : past, starts = old.map((start): Start => start.off === null && (struck || !held) ? { ...start, off: now } : start);
    if (sound) {
      const tree = describeSound(sound);
      if (struck) {
        const taken = new Set(starts.map(start => start.lane)), free = Array.from({ length: lanes }, (_, i) => i).find(i => !taken.has(i));
        starts.push({ at: now, off: null, gone: null, tree, lane: free ?? (starts[starts.length - 1].lane + 1) % lanes });
      } else if (starts.at(-1)?.tree) starts[starts.length - 1] = { ...starts[starts.length - 1], tree };
    }
    const ringing = starts.filter(start => start.tree && start.gone === null);
    const crowd = new Set(ringing.slice(0, Math.max(0, ringing.length - most)));
    const sounds: Sound[] = [], levels: number[] = [], shown: Shown[] = [], next: Start[] = [];
    for (let start of starts) {
      if (crowd.has(start)) start = { ...start, gone: now };
      const since = now - start.at;
      if (start.tree) {
        const { sound, ends } = build(start.tree, String(start.at), { since, released: start.off === null ? null : start.off - start.at, step });
        const gone = start.gone === null ? null : now - start.gone, level = gone === null ? 1 : Math.max(0, 1 - (gone + step) / fade);
        if (since > ends + near || gone !== null && gone > fade - near) start = { ...start, tree: null, ends: Math.min(ends, since) };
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
    return {
      sound: typeOf("sound") || sounds.length ? createSound("mix", { from: sounds, levels, key: "all" }) : null,
      starts: next, last, due: wanted && !struck, shown, struck: last === null ? null : now - last,
    };
  },
  display: ({ start, startPressed }, { shown = [], struck = null }) =>
    plate(strip(shown, !!typeOf("sound")), pad(startPressed || start === true, struck)),
});
