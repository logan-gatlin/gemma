import { createPoints, input, node, number, output, ui, vector } from "@gemma/core";
import { solidScreen } from "./copies-screen.ts";
import { angles, home, lookAround } from "./orbit.ts";
import { spotsShape } from "./places.ts";
import { portrait } from "./portrait.ts";
import { linesShape, type Lines } from "./shapes.ts";
import { bare, trailed, type Tail } from "./tails.ts";

const { cos, max, min, sin } = Math, longest = 60, few = 48, tails = 5;
const nobody = createPoints({ position: vector(3) }, { position: [] }, 0);

function sample(duration: number, thickness: number): Lines {
  const places = Array.from({ length: few * tails }, (_, i) => {
    const tail = Math.floor(i / few), back = i % few / (few - 1), turn = 1.7 * tail - min(6, 4 * max(0, duration)) * back, far = 70 + 34 * tail;
    return [far * cos(turn), 70 * sin(1.3 * tail + turn), far * sin(turn), 1 - back];
  });
  const from = Array.from({ length: places.length }, (_, i) => i).filter(i => (i + 1) % few);
  return {
    points: createPoints({ position: vector(3), scale: number() }, { position: places.flatMap(place => place.slice(0, 3)), scale: places.map(place => place[3]) }, places.length),
    links: createPoints({ from: number(), to: number() }, { from, to: from.map(i => i + 1) }, from.length), width: max(0, thickness),
  };
}

export default node({
  name: "Trail",
  description: "Draw a line behind every moving point, along the way it came",
  tags: ["trails", "tail", "path", "motion trail", "ribbon", "comet", "streak", "echo", "light painting", "particle trail", "line", "points", "pop", "sop", "3d"],
  accent: "#8fd0c0",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-linecap="round">
    <path d="M2 15.5c1.4-.4 2.6-1 3.7-1.8" stroke-width=".9" stroke-opacity=".5"/><path d="M5.7 13.7c2-1.4 3-3.3 4.2-5.2" stroke-width="1.7" stroke-opacity=".75"/>
    <path d="M9.9 8.5c.8-1.3 1.7-2.4 3-3.2" stroke-width="2.6"/><circle cx="13.6" cy="4.8" r="2.4" fill="currentColor" stroke="none"/>
  </svg>`,
  remembers: true,
  everyTick: true,
  inputs: {
    points: input(spotsShape, null, "The moving points to follow."),
    duration: input(number(), 0.5, "How long each piece of the line stays, in seconds."),
    thickness: input(number(), 5, "How thick the lines are."),
  },
  types: {} as { state: Tail & { readonly span: number } },
  config: { view: home },
  view: ["view"],
  validate: { view: angles },
  outputs: { lines: output(linesShape, "The lines, for Render or Object.") },
  execute({ inputs: { points, duration, thickness }, connected, previous, saveState, delta, simulationHz, rest }) {
    if (!connected.includes("points")) {
      saveState(null);
      rest();
      return null;
    }
    const state = previous?.state ?? { ...bare, span: 0 }, span = duration === null ? state.span : max(0, min(longest, duration)) * simulationHz;
    const { lines, state: next } = trailed(span ? points ?? nobody : nobody, state, { span, width: max(0, thickness ?? 0), ticks: Math.round(delta * simulationHz) });
    saveState({ ...next, span });
    if (!points && !lines.points.length) rest();
    return duration === null || thickness === null ? null : { lines };
  },
  preview({ inputs: { duration, thickness }, outputs, config: { view }, connected }) {
    const lines = connected.includes("points") || duration === null || thickness === null ? outputs.lines : sample(duration, thickness);
    return lines && portrait([lines], view);
  },
  actions: { look: lookAround },
  display(context) {
    const { ports: { points }, preview, error } = context;
    return [ui.column([
      ui.ports(solidScreen(preview, { veiled: !points.connected, error }), { input: "points", output: "lines" }),
      ui.number("duration", { format: "duration", min: 0, max: longest }),
      ui.number("thickness", { min: 0, step: 0.1 }),
    ])];
  },
});
