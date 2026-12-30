import { all, type Points, type Vector2, type Vector3, type Range, type Step, type Seconds } from "@gemma/core";
import { field, plate } from "@gemma/ui";
import { number, period, plugged, points, vector } from "@gemma/core/internal.ts";
import { fromRecord } from "@gemma/graphics/pass.ts";
import { preview } from "./copies-screen.ts";
import { home } from "./orbit.ts";
import { type Place } from "./places.ts";
import { portrait } from "./portrait.ts";
import { type Lines } from "./shapes.ts";
import { bare, trailed, type Tail } from "./tails.ts";

const { cos, min, sin } = Math, few = 48, tails = 5;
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

type Row = {
  /** The moving points to follow. */
  points: Points<Place> | readonly (number | Vector2 | Vector3 | Place | null)[] | null;
  /** How long each piece of the line stays, in seconds. */
  life: Seconds<0, 60> | null;
  /** How thick the lines are. */
  thickness: Range<0> & Step<0.1> | null;
};

type Result = {
  /** The lines, for Render or Object. */
  lines: Lines | null;
};

export default class Trail {
  static meta = {
    name: "Trail",
    description: "Draw a line behind every moving point, along the way it came",
    tags: ["trails", "tail", "path", "motion trail", "ribbon", "comet", "streak", "echo", "light painting", "particle trail", "line", "points", "pop", "sop", "3d"],
    accent: "#8fd0c0",
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-linecap="round">
      <path d="M2 15.5c1.4-.4 2.6-1 3.7-1.8" stroke-width=".9" stroke-opacity=".5"/><path d="M5.7 13.7c2-1.4 3-3.3 4.2-5.2" stroke-width="1.7" stroke-opacity=".75"/>
      <path d="M9.9 8.5c.8-1.3 1.7-2.4 3-3.2" stroke-width="2.6"/><circle cx="13.6" cy="4.8" r="2.4" fill="currentColor" stroke="none"/>
    </svg>`,
  };
  view = home;
  life: Seconds<0, 60> = 0.5;
  thickness: Range<0> & Step<0.1> = 5;

  private trails: { span: number; tail: Tail }[] = [];

  execute(given: readonly Row[]): Result[] {
    const wired = plugged("points"), tick = period();
    this.trails.length = given.length;
    return given.map(({ points, life, thickness }, i) => {
      const past = this.trails[i], old = wired && past ? past.tail : bare, span = life ?? past?.span ?? 0;
      const time = points || old.rows ? performance.now() / 1000 : 0;
      const { lines, state } = trailed(span ? points ?? nobody : nobody, old, { span, width: thickness ?? 0, time, period: tick });
      this.trails[i] = { span, tail: state };
      return { lines: wired && life !== null && thickness !== null ? lines : null };
    });
  }

  display({ life, thickness }: Row) {
    const { outputs, index } = all<Trail>(), unwired = !plugged("points");
    const drawn = outputs[index] && (unwired && life !== null && thickness !== null ? sample(life, thickness) : outputs[index].lines);
    return plate(
      preview(this, drawn && portrait([drawn], this.view), unwired).ports({ input: "points", output: "lines" }),
      field("life"), field("thickness"),
    );
  }
}
