import { delta, input, node, number, output, points, typeOf, ui, vector } from "@gemma/core";
import { fromRecord } from "@gemma/graphics/pass.ts";
import { solidScreen } from "./copies-screen.ts";
import { lookAround, viewSetting } from "./orbit.ts";
import { spotsShape } from "./places.ts";
import { portrait } from "./portrait.ts";
import { linesShape, type Lines } from "./shapes.ts";
import { bare, trailed, type Tail } from "./tails.ts";

const { cos, max, min, round, sin } = Math, longest = 60, few = 48, tails = 5;
const nobody = fromRecord(points({ position: vector(3) }), { length: 0, position: [] });

function sample(life: number, thickness: number): Lines {
  const places = Array.from({ length: few * tails }, (_, i) => {
    const tail = Math.floor(i / few), back = i % few / (few - 1), turn = 1.7 * tail - min(6, 4 * life) * back, far = 70 + 34 * tail;
    return [far * cos(turn), 70 * sin(1.3 * tail + turn), far * sin(turn), 1 - back];
  });
  const from = Array.from({ length: places.length }, (_, i) => i).filter(i => (i + 1) % few);
  return {
    points: fromRecord(points({ position: vector(3), scale: number() }), { length: places.length, position: places.flatMap(place => place.slice(0, 3)), scale: places.map(place => place[3]) }),
    links: fromRecord(points({ from: number(), to: number() }), { length: from.length, from, to: from.map(i => i + 1) }), width: thickness,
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
  settings: { view: viewSetting },
  inputs: {
    points: input(spotsShape, null, "The moving points to follow."),
    life: input(number({ min: 0, max: longest, unit: "s" }), 0.5, "How long each piece of the line stays, in seconds."),
    thickness: input(number({ min: 0, step: 0.1 }), 5, "How thick the lines are."),
  },
  outputs: { lines: output(linesShape, "The lines, for Render or Object.") },
  execute({ points, life, thickness }, { hz: known = 0, span: held = 0, tail: past = bare }: { readonly hz?: number; readonly span?: number; readonly tail?: Tail }) {
    const wired = !!typeOf("points"), old = wired ? past : bare, seconds = points || old.rows ? delta() : 0, hz = seconds ? max(known, round(1 / seconds)) : known;
    const span = life === null ? held : life * hz, ticks = seconds && performance.now() ? round(seconds * hz) : 0;
    const { lines, state } = trailed(span ? points ?? nobody : nobody, hz > known ? bare : old, { span, width: thickness ?? 0, ticks });
    return {
      lines: wired && life !== null && thickness !== null ? lines : null, hz, span, tail: state,
      picture: ({ life, thickness, view }, { lines }) => {
        const drawn = typeOf("points") || life === null || thickness === null ? lines : sample(life, thickness);
        return drawn && portrait([drawn], view);
      },
    };
  },
  actions: { look: lookAround },
  display({ ports: { points }, error }, { picture }) {
    return [ui.column([
      ui.ports(solidScreen(picture, { veiled: !points.connected, error }), { input: "points", output: "lines" }),
      ui.number("life"),
      ui.number("thickness"),
    ])];
  },
});
