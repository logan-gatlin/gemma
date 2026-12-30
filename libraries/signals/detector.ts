import { gp } from "@gemma/core";
import { grid } from "@gemma/core/internal.ts";
import { canvas, field, plate } from "@gemma/ui";

const width = 212, height = 116, right = 198, came = 30, went = 72;

type Mode = "rise" | "change";
type Row = readonly [time: number, input: unknown, output: unknown];
const span = 4;

function scope(signal: Signal | undefined, input: unknown, mode: Mode) {
  const left = mode === "change" ? 14 : 34, now = signal?.now ?? 0, start = now - span;
  const points: readonly Row[] = signal?.points.length ? signal.points : [[0, input, false]];
  const x = (time: number) => Math.max(left, Math.min(right, left + (time - start) / span * (right - left)));
  const shown = points.slice(Math.max(0, points.findLastIndex(([time]) => time <= start)));
  const numbers = shown.map(([, value]) => value).filter(value => typeof value === "number"), min = Math.min(0, ...numbers), max = Math.max(1, ...numbers);
  return canvas(width, height, p => {
    p.rect(0, 0, width, height, "glass");
    grid(p, left, 13, right, 89);
    function channel(index: 1 | 2, center: number, color: string) {
      const y = (value: unknown) => {
        if (typeof value === "boolean") return center + (value ? -12 : 12);
        if (typeof value !== "number") return center;
        const scale = Math.max(Math.abs(min), max), level = (value / scale - min / scale) / (max / scale - min / scale);
        return Math.round((center + 12 - level * 24) * 100) / 100;
      };
      let level = y(shown[0][index]), path = `M${left} ${level}`;
      for (const row of shown.slice(1)) {
        const next = y(row[index]);
        if (level !== next) path += `H${x(row[0]).toFixed(2)}V${next}`;
        else if (index === 1 && typeof row[1] === "object" && row[2]) path += `H${x(row[0]).toFixed(2)}v-10v10`;
        level = next;
      }
      p.path(path + "H" + right, { stroke: color, width: 5, opacity: 0.15 });
      p.path(path + "H" + right, { stroke: color, width: 2.1 });
      p.circle(right, level, 3, color);
    }
    channel(1, came, "cable");
    channel(2, went, "#ffda50");
    if (mode === "rise") {
      const starts = shown.flatMap((row, i) => i && shown[i - 1][1] === false && row[1] === true ? [x(row[0])] : []);
      const marks = starts.map((at, i) => {
        const room = Math.min(at - (starts[i - 1] ?? -Infinity), (starts[i + 1] ?? Infinity) - at);
        const r = Math.min(5, Math.round(45 * room) / 100);
        return r > 1 ? `M${gp.point([at - r, came + 0.9 * r])}h${2 * r}l${-r} ${-1.8 * r}Z` : "";
      }).join("");
      if (marks) p.path(marks, { fill: "hand" });
      p.path("M9 53h7v-11h7M12.5 48.5l3.5-3.5 3.5 3.5", { stroke: "hand", width: 1.7 });
    }
    for (const t of [0, 0.5, 1] as const) p.show(t ? `−${span * t}s` : "0", right - t * (right - left), 102, undefined, undefined, {
      size: 11, color: "quiet", align: t === 1 ? "start" : t ? "center" : "end",
    });
  });
}

export class Signal {
  value: unknown;
  pulse?: boolean;
  until = 0;
  points: Row[] = [];
  now = 0;

  update(value: unknown, hold: number | null, fire: boolean, limit: number) {
    const hit = fire && hold !== null;
    const changed = value !== this.value;
    const recent = this.points.at(-1);
    if (!changed && !hit && !this.pulse && recent && this.now - recent[0] >= span) return false;
    this.now = performance.now() / 1000;
    if (hit) this.until = this.now + hold;
    const pulse = hit || !!this.pulse && this.now < this.until - 1e-9;
    if (changed || pulse !== this.pulse) {
      this.points.push([this.now, typeof value === "object" ? null : value, pulse]);
      let first = Math.max(0, this.points.length - limit);
      while (first + 1 < this.points.length && this.points[first + 1][0] <= this.now - span) first++;
      if (first) this.points.splice(0, first);
    }
    this.value = value;
    this.pulse = pulse;
    return pulse;
  }
}


export function monitor(signal: Signal | undefined, value: unknown, mode: Mode) {
  return plate(
    scope(signal, value, mode).ports({ input: mode === "rise" ? "trigger" : "value", at: came / height }).ports({ output: "pulse", at: went / height }),
    field("hold"),
  );
}
