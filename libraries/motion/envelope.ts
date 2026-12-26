import { boolean, clamp, filled, gp, input, instruments, node, number, output, ui, type Port, type Vector2 } from "@gemma/core";
import { key } from "./transport.ts";

const width = 236, height = 124, lane = 58, plateau = 34, left = 13, top = 18, bottom = height - 16, tall = bottom - top;
const middle = 0.2, farthest = 0.96;
const times = ["attack", "decay", "release"] as const, names = ["attack", "decay", "sustain", "release"] as const;
type Name = typeof names[number];
type Stage = "idle" | Name;
interface State { readonly stage: Stage; readonly level: number; readonly from?: number }

const idle: State = { stage: "idle", level: 0 }, held: readonly Stage[] = ["attack", "decay", "sustain"];
const stretch = (seconds: number) => Math.max(0, seconds) / (Math.max(0, seconds) + middle);

function advance({ stage, level, from = 0 }: State, on: boolean, { attack, decay, sustain, release }: Record<Name, number>, time: number): State {
  const low = clamp(sustain), spent = (need: number) => {
    const enough = !(time < need - 1e-9);
    time -= need;
    return enough;
  };
  if (on !== held.includes(stage)) {
    time = 0;
    if (on) stage = "attack";
    else if (stage !== "release" && stage !== "idle") [stage, from] = ["release", level];
  }
  if (stage === "attack") {
    if (!spent((1 - level) * Math.max(0, attack))) return { stage, level: 1 + time / attack };
    [stage, level] = ["decay", 1];
  }
  if (stage === "decay") {
    if (level > low && !spent((level - low) * Math.max(0, decay) / (1 - low))) return { stage, level: low - time * (1 - low) / decay };
    stage = "sustain";
  }
  if (stage === "sustain") return { stage, level: low };
  if (stage === "release" && from > 0 && !spent(level / from * Math.max(0, release))) return { stage, level: -time * from / release, from };
  return idle;
}

function corners(values: Record<Name, number>): Record<"start" | Name, Vector2> {
  const [a, d, r] = times.map(name => lane * stretch(values[name])), x = [left, left + a, left + a + d];
  const y = (n: number) => bottom - tall * n, low = y(clamp(values.sustain));
  return { start: [x[0], bottom], attack: [x[1], top], decay: [x[2], low], sustain: [x[2] + plateau, low], release: [x[2] + plateau + r, bottom] };
}

function bead({ stage, level, from = 0 }: State, { start, attack, decay, sustain, release }: ReturnType<typeof corners>): Vector2 {
  const y = bottom - tall * level, between = ([a]: Vector2, [b]: Vector2, share: number) => a + (b - a) * clamp(share), low = (bottom - decay[1]) / tall;
  if (stage === "attack") return [between(start, attack, level), y];
  if (stage === "decay") return [between(attack, decay, (1 - level) / (1 - low)), y];
  return stage === "sustain" ? [(decay[0] + sustain[0]) / 2, y] : [between(sustain, release, 1 - level / from), y];
}

function screen(values: { readonly [K in Name]: number | null }, ports: { readonly [K in Name]: Port }, state: State | null) {
  const { mint, amber, ivory } = instruments, at = filled(values) ? corners(values) : null;
  const free = (name: Name) => !ports[name].connected || name === "decay" && !ports.sustain.connected;
  const face = instruments.face(width, height, p => {
    p.well(0, 0, width, height);
    p.graticule(left, top, width - left, bottom, 6, 4);
    if (!at) return p.note("—");
    const points = Object.values(at), line = gp.trail(points);
    p.draw.path(line + "Z", { fill: gp.fade(mint, 0.12) });
    p.trace(line, mint, 2.2);
    if (state && state.stage !== "idle") {
      const [x, y] = bead(state, at);
      p.line(x, y, x, bottom, gp.fade(ivory, 0.5), 1.2);
      p.draw.circle(x, y, 4, { fill: ivory });
    }
    for (const name of times) p.bead(...at[name], 6.5, !free(name), amber);
  });
  const grips = at ? times.map(name => instruments.grip(at[name], free(name) && "pull", name).cursor(name === "decay" ? "grab" : "ew-resize")) : [];
  return ui.fixed(width, height, gp.div().sizeFull().relative().child(face).children(grips));
}

export default node({
  name: "Envelope", accent: "#7bbcff",
  description: "Rise when Start goes on, stay while it is on, and fall when it goes off",
  tags: ["trigger", "play once", "animate in", "transition", "start", "adsr", "attack", "decay", "sustain", "release", "gate", "note", "fade in", "fade out", "synth", "shape", "volume"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M1.8 15 5.4 3l3 5.4h4L16.2 15"/>
  </svg>`,
  types: {} as { state: State; report: State; data: { pull: typeof times[number] } },
  remembers: true,
  everyTick: true,
  config: { startPressed: false },
  inputs: {
    start: input(boolean(), null, "Rises when this turns on, and falls when it turns off.", { role: "optional" }),
    attack: input(number(), 0.1, "How long it takes to rise to 1, in seconds."),
    decay: input(number(), 0.2, "How long it takes to sink from 1 to the held level, in seconds."),
    sustain: input(number(), 0.6, "The level it holds while Start stays on, from 0 to 1."),
    release: input(number(), 0.5, "How long it takes to fall to 0 after Start turns off, in seconds."),
  },
  outputs: { value: output(number(), "The rising and falling number, from 0 to 1.") },
  execute({ inputs: { start, ...values }, config, previous, delta, saveState, report, rest }) {
    if (!filled(values)) {
      rest();
      return null;
    }
    const state = advance(previous?.state ?? idle, !!start || config.startPressed, values, delta);
    saveState(state);
    report(state);
    if (state.stage === "sustain" || state.stage === "idle") rest();
    return { value: state.level };
  },
  actions: {
    pull({ start, dx, dy, moved, data: name }) {
      const last = start[name];
      if (last === null || start.sustain === null) return {};
      const from = stretch(last), time = (way: number) => {
        const share = Math.max(0, Math.min(Math.max(from, farthest), from + way / lane));
        return middle * share / (1 - share);
      };
      return { [name]: moved(last, dx, time), ...name === "decay" && { sustain: moved(start.sustain, -dy, 1 / tall, { min: 0, max: 1 }) } };
    },
  },
  display(context) {
    const { config, ports, report } = context, time = { format: "duration", min: 0 } as const;
    return [
      ui.ports(screen(instruments.samples(context, names), ports, report), { output: "value" }),
      ui.ports(key("start", config.startPressed || ports.start.value === true, width), { input: "start" }),
      ...names.map(name => ui.number(name, name === "sustain" ? { format: "percentage", min: 0, max: 1, span: [0, 1] } : time)),
    ];
  },
});
