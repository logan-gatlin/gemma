import { boolean, gp, input, node, number, output, type Remembered, type Kind, delta } from "@gemma/core";
import { traceOf, traced } from "@gemma/core/internal.ts";
import { canvas, field, plate } from "@gemma/ui";

const width = 212, height = 116, right = 198, came = 30, went = 72;

type Mode = "rise" | "change";
type Row = readonly [time: number, input: unknown, output: unknown];
function scope(last: Remembered, input: unknown, output: unknown, mode: Mode) {
  const left = mode === "change" ? 14 : 34;
  const { now, span, points: known } = traceOf(last), points: readonly Row[] = known.length ? known : [[0, input, output]], start = now - span;
  const x = (time: number) => Math.max(left, Math.min(right, left + (time - start) / span * (right - left)));
  const shown = points.slice(Math.max(0, points.findLastIndex(([time]) => time <= start)));
  const numbers = shown.map(([, value]) => value).filter(value => typeof value === "number"), min = Math.min(0, ...numbers), max = Math.max(1, ...numbers);
  return canvas(width, height, p => {
    p.rect(0, 0, width, height, "glass");
    for (let i = 0; i <= 8; i++) p.rect(left + (right - left) * i / 8, 13, 1, 76, "#253a3c");
    for (let i = 0; i <= 4; i++) p.rect(left, 13 + i * 19, right - left, 1, "#253a3c");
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

export function detector<T>(name: string, shape: Kind<T>, fires: (now: unknown, before: unknown) => boolean, description: string, icon: string, mode: Mode = "change") {
  const rise = mode === "rise", port = rise ? "trigger" : "value";
  return node({
    name, description, icon, accent: "#ffbc73", tags: ["edge", "change", "pulse", "event"],
    inputs: {
      [port]: input(shape, null, rise ? "Makes a pulse each time this turns on." : "The value to watch."),
      hold: input(number({ min: 0, unit: "s" }), 0.1, "How long the pulse stays on, in seconds."),
    },
    outputs: { pulse: output(boolean(), `On for a moment each time ${rise ? "Trigger turns on" : "the value changes"}.`) },
    execute(given, last) {
      const { hold } = given, value = given[port], before = last[port], fired = hold !== null && before !== undefined && fires(value, before);
      const lasts = fired || last.pulse === true, now = lasts ? performance.now() / 1000 : 0, until: number = fired ? now + Math.max(delta(), hold as number) : last.until ?? 0, pulse = lasts && now < until - 1e-9;
      if (value !== before || pulse !== last.pulse) traced(typeof value === "object" ? null : value, pulse);
      else traced();
      return { pulse, until };
    },
    display: (given, last) => plate(
      scope(last, given[port], last.pulse, mode).ports({ input: port, at: came / height }).ports({ output: "pulse", at: went / height }),
      field("hold", { min: 0.001 }),
    ),
  });
}
