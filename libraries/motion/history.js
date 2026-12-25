import { any, array, input, isList, number, ui, withGaps } from "@gemma/core";
import { track } from "./track.js";

const longest = 60, most = 1000;
const media = shape => shape === "sound" || shape !== null && typeof shape === "object" && !Object.hasOwn(shape, "literal") &&
  (["texture", "mesh"].some(kind => Object.hasOwn(shape, kind)) || Object.values(shape).some(media));

function between(a, b, part) {
  if (typeof a === "number" && typeof b === "number") {
    const mixed = a + (b - a) * part;
    return Number.isFinite(mixed) ? mixed : a;
  }
  if (a === null || b === null || typeof a !== "object" || typeof b !== "object") return a;
  if (Array.isArray(a)) return a.length === b.length ? withGaps(a.map((item, i) => between(item, b[i], part))) : a;
  return Object.fromEntries(Object.entries(a).map(([key, item]) => [key, between(item, b[key] ?? null, part)]));
}

export default {
  name: "History", accent: "#7bbcff",
  description: "List the values that something had lately, from the oldest to the present one",
  tags: ["trail", "past", "echo", "record", "buffer", "recent", "samples", "log", "memory", "trace", "graph"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M1.8 13.6v0M5 9.6v0" stroke-width="1.8"/><path d="M8.4 8.2v0" stroke-width="2.8"/><circle cx="13.6" cy="6" r="2.6"/>
  </svg>`,
  stateful: true,
  inputs: { value: any(), duration: input(number(), 1), count: input(number(), 10) },
  outputs({ shapes, connected }) {
    if (media(shapes.value)) throw "History keeps numbers, points and texts, not pictures, sounds or meshes.";
    return { history: array(connected.includes("value") ? shapes.value : number()) };
  },
  execute({ inputs: { value, duration, count }, previous, delta, simulationHz, saveState, rest }) {
    if (value === null || duration === null || count === null) {
      saveState(null);
      rest();
      return null;
    }
    const span = Math.max(0, Math.min(longest, duration)) * simulationHz;
    const room = Math.ceil(span) + 1, ticks = Math.round(delta * simulationHz), old = previous?.state ?? [];
    const missed = old.length ? Math.min(ticks - 1, room) : 0;
    const passed = Array.from({ length: missed }, (_, i) => between(old.at(-1), value, 1 - (missed - i) / ticks));
    const past = [...old, ...passed, value].slice(-room), last = past.length - 1;
    saveState(past);
    const parts = Math.max(1, Math.min(most, Math.floor(count))) - 1;
    return { history: Array.from({ length: parts + 1 }, (_, i) => {
      const at = Math.max(0, last - (parts && span * (parts - i) / parts)), tick = Math.floor(at);
      return at === tick ? past[tick] : between(past[tick], past[tick + 1], at - tick);
    }) };
  },
  display: context => [
    ui.ports(track(context.output("history"), isList(context.ports.value.shape ?? any())), { input: "value", output: "history" }),
    ui.number("duration", { format: "duration", min: 0, max: longest }),
    ui.number("count", { format: "integer", min: 1, max: most }),
  ],
};
