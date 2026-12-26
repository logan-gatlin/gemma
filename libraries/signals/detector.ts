import { boolean, gp, input, instruments, node, number, output, ui, type Align, type Face, type Kind } from "@gemma/core";

const width = 212, height = 116, right = 198, came = 30, went = 72;

type Mode = "rise" | "change";
type Row = readonly [time: number, input: unknown, output: unknown];
function scope(history: Face["trace"], input: unknown, output: unknown, mode: Mode) {
  const { mint, amber, low } = instruments, left = mode === "change" ? 14 : 34;
  const { now, span, points }: { now: number; span: number; points: readonly Row[] } = history ?? { now: 0, span: 4, points: [[0, input, output]] }, start = now - span;
  const x = (time: number) => Math.max(left, Math.min(right, left + (time - start) / span * (right - left)));
  const shown = points.slice(Math.max(0, points.findLastIndex(([time]) => time <= start)));
  const numbers = shown.map(([, value]) => value).filter(value => typeof value === "number"), min = Math.min(0, ...numbers), max = Math.max(1, ...numbers);
  return instruments.screen(height, p => {
    p.graticule(left, 13, right, 89, 8, 4);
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
      p.trace(path + "H" + right, color, 2.1);
      p.draw.circle(right, level, 3, { fill: color });
    }
    channel(1, came, mint);
    channel(2, went, "#ffda50");
    if (mode === "rise") {
      const starts = shown.flatMap((row, i) => i && shown[i - 1][1] === false && row[1] === true ? [x(row[0])] : []);
      const marks = starts.map((at, i) => {
        const room = Math.min(at - (starts[i - 1] ?? -Infinity), (starts[i + 1] ?? Infinity) - at);
        const r = Math.min(5, Math.round(45 * room) / 100);
        return r > 1 ? `M${gp.point([at - r, came + 0.9 * r])}h${2 * r}l${-r} ${-1.8 * r}Z` : "";
      }).join("");
      if (marks) p.draw.path(marks, { fill: amber });
      p.path("M9 53h7v-11h7M12.5 48.5l3.5-3.5 3.5 3.5", amber, 1.7);
    }
    const print = (at: number, label: string, align: Align) => p.text(label, at, 106, low, 11, align, 38, false);
    print(left, `−${span}s`, "start");
    print((left + right) / 2, `−${span / 2}s`, "middle");
    print(right, "Now", "end");
  }, width);
}

interface Edges { changed(input: string): boolean; rises(input: string): boolean }
export function detector<T>(name: string, shape: Kind<T>, fires: (edges: Edges) => boolean, description: string, icon: string, mode: Mode = "change") {
  const rise = mode === "rise", port = rise ? "trigger" : "value";
  return node({
    name, description, icon, accent: "#ffbc73", tags: ["edge", "change", "pulse", "event"],
    types: {} as { state: number },
    remembers: true,
    everyTick: true,
    inputs: {
      [port]: input(shape, null, rise ? "Makes a pulse each time this turns on." : "The value to watch."),
      duration: input(number({ min: 0, unit: "s" }), 0.1, "How long the pulse stays on, in seconds."),
    },
    outputs: { pulse: output(boolean(), `On for a moment each time ${rise ? "Trigger turns on" : "the value changes"}.`) },
    execute(context) {
      const { inputs, previous, changed, tick, ticksFor, saveState, recordTrace, rest } = context;
      let until = previous?.state ?? 0;
      if (inputs.duration !== null && fires(context)) {
        until = tick + Math.max(1, ticksFor(inputs.duration));
        saveState(until);
      }
      const high = tick < until;
      if (!high) rest();
      if (!previous || changed(port) || previous.outputs.pulse !== high) recordTrace(inputs[port], high);
      return { pulse: high };
    },
    display: context => [
      instruments.mount(scope(context.trace, context.ports[port].value, context.outputs.pulse, mode), { [port]: came }, { pulse: went }),
      ui.number("duration", { min: 0.001 }),
    ],
  });
}
