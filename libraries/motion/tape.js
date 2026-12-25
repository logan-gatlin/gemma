import { mkdirSync } from "node:fs";
import { any, boolean, clamp, input, instruments, number, output, string, ui, withGaps, wrapped } from "@gemma/core";
import { between, filled, media } from "./past.js";
import { blank, drawn, open, step } from "./take.js";
import { deck, height } from "./tape-face.js";

const longest = 600, largest = 64e6, patience = 0.5, near = 1e-6;
const others = "Tape records numbers, positions, colors and texts. For pictures and sounds there is Save.";
const kinds = { filters: [["Takes", ["json"]]] };
const fresh = { file: "", began: 0, position: null, reel: null, held: null, full: null };

function hindrance({ inputs, connected, saver }) {
  if (!connected.includes("value")) return "Connect a cable to Value.";
  if (/"(?:resourceId|voice)":/.test(JSON.stringify(inputs.value))) return others;
  return saver.playing ? null : "Press play first. A tape records while the project plays.";
}

function recorded(reel, values, saver) {
  let { kept, size } = reel;
  const words = values.map(value => {
    const [next, text] = step(kept, value);
    kept = next;
    size += text.length + 8 * next.numbers.length;
    return text;
  });
  saver.text((reel.strip.count ? "," : "") + words, "]}");
  return { ...reel, kept, last: values.at(-1), size, strip: drawn(reel.strip, values) };
}

function either(a, b) {
  if (typeof a === "boolean") return a || b === true;
  if (a === null || b === null || typeof a !== "object" || typeof b !== "object") return a;
  if (Array.isArray(a)) return withGaps(a.map((item, i) => either(item, b[i] ?? null)));
  return Object.fromEntries(Object.entries(a).map(([key, item]) => [key, either(item, b[key] ?? null)]));
}

function played({ hz, at: valueAt, switches }, { start, end }, from, to, loop) {
  const last = Math.max(0, Math.ceil(end * hz - near) - 1);
  const spot = position => {
    const at = (start + clamp(wrapped(position, end - start, loop), 0, end - start)) * hz, whole = Math.round(at);
    return Math.min(last, Math.abs(at - whole) < near ? whole : at);
  };
  const at = spot(to), first = Math.floor(at), value = between(valueAt(first), valueAt(Math.min(last, first + 1)), at - first);
  const steps = switches && from !== null ? Math.round(Math.abs(to - from) * hz) : 0;
  if (steps < 2 || steps > hz / 2) return value;
  return Array.from({ length: steps - 1 }, (_, i) => valueAt(Math.floor(spot(from + (to - from) * (i + 1) / steps)))).reduce(either, value);
}

const cutOf = ({ start, end, of }, { hz, count }) => of === count ? { start, end } : { start: 0, end: count / hz };

export default {
  name: "Tape", accent: "#7bbcff",
  description: "Record how a value changes and play it again",
  tags: ["take", "record", "loop", "looper", "recorder", "capture", "motion", "gesture", "automation", "replay", "play", "keyframes", "memory"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <circle cx="5" cy="8" r="3.2"/><circle cx="13" cy="8" r="3.2"/><path d="M5 11.2h8"/>
  </svg>`,
  remembers: true,
  everyTick: true,
  saves: true,
  instead: { file: ["value", "record"] },
  config: { recordPressed: false, trim: { start: 0, end: 0, of: 0 } },
  inputs: {
    value: input(any(), null, "The value to record.", { role: "optional" }),
    record: input(boolean(), null, "Records while this is on.", { role: "optional" }),
    time: input(number(), null, "The moment to play, in seconds, instead of running by itself.", { role: "optional" }),
    progress: input(number(), null, "Where to play, from 0 for the start to 1 for the end, instead of running by itself.", { role: "optional" }),
    loop: input(boolean(), true, "Whether it starts again after the end."),
    file: input(string(), "", "The path of the file that keeps the recording."),
  },
  outputs({ shapes, connected }) {
    if (media(shapes.value)) throw others;
    return {
      value: output(connected.includes("value") ? shapes.value : any(), "The recorded value at this moment."),
      duration: output(number(), "How long it lasts, in seconds."),
    };
  },
  when: {
    time: ({ connected }) => !connected.includes("progress"),
    loop: ({ connected }) => !connected.includes("progress"),
  },
  lasts: "duration",
  execute(context) {
    const { inputs, config, connected, previous, tick, delta, simulationHz, saver, saveState, report, rest } = context;
    const { value, time, progress } = inputs, file = inputs.file?.trim() ?? "", ticks = Math.max(1, Math.round(delta * simulationHz));
    const key = saver.turned("key", config.recordPressed), cable = saver.turned("record", inputs.record === true);
    const state = { ...previous?.state ?? fresh };
    if (file !== state.file) Object.assign(state, { file, began: tick, position: null, held: null, full: state.held && state.full });
    if (state.reel) {
      let { reel } = state;
      const on = saver.seconds !== null, stops = key || cable === false, room = longest * simulationHz - reel.strip.count;
      if (on && !stops) {
        reel = state.reel = recorded(reel, [...filled(reel.last, value, ticks, room - 1), value], saver);
        if (reel.strip.count >= longest * simulationHz) state.full = "10 min";
        else if (reel.size >= largest) state.full = "64 MB";
      }
      if (!on || stops || state.full) {
        saver.finish();
        Object.assign(state, { reel: null, held: { value: reel.first, strip: reel.strip, until: null } });
      }
    } else if (key || cable && saver.playing || saver.refused) {
      const trouble = hindrance(context);
      saver.complain(trouble);
      if (!trouble && (key || cable)) {
        mkdirSync("assets", { recursive: true });
        saver.start("assets/tape.json", "file");
        saver.text(`{"hz":${simulationHz},"steps":[`, "]}");
        Object.assign(state, { reel: recorded({ first: value, size: 0, strip: blank }, [value], saver), held: null, full: null });
      }
    }
    if (state.held && !saver.busy) {
      state.held = { ...state.held, until: state.held.until ?? tick + patience * simulationHz };
      if (tick >= state.held.until) state.held = null;
    }
    const { reel, held, full } = state;
    if (reel || held || !file) {
      saveState(state);
      if (!reel && !held) rest();
      report({ recording: reel && reel.strip.count / simulationHz, strip: (reel ?? held)?.strip ?? null, full });
      return { value: held ? held.value : value, duration: null };
    }
    const take = open(file), cut = cutOf(config.trim, take), length = cut.end - cut.start, led = connected.includes("progress"), wired = led || connected.includes("time"), loop = !led && inputs.loop;
    const position = led ? progress === null ? null : clamp(progress) * length : wired ? time : (tick - state.began) / simulationHz;
    const moment = wrapped(position, length, loop), result = moment === null ? null : played(take, cut, wired ? state.position : position && position - ticks / simulationHz, position, loop);
    saveState({ ...state, position });
    report({
      strip: take.strip, seconds: take.count / take.hz, of: take.count, cut, full,
      at: moment && clamp(moment, 0, length),
    });
    return { value: result, duration: length };
  },
  actions: {
    trim({ dx, dy, moved, data: { key, cut, seconds, unit, of } }) {
      if (!dx && !dy) return {};
      const least = seconds / of, limits = key === "start" ? { min: 0, max: cut.end - least } : { min: cut.start + least, max: seconds };
      return { trim: { ...cut, of, [key]: moved(cut[key], dx, unit, limits) } };
    },
  },
  display(context) {
    const { config, ports, report, error } = context, file = instruments.sample(context, "file")?.trim();
    const face = deck({
      report, error, file, ejects: !!file && !ports.file.connected, live: ports.value.connected,
      down: config.recordPressed || ports.record.value === true,
    });
    return [
      instruments.mount(face, { value: 25, record: 75, time: 125 }, { value: 50, duration: height - 25 }),
      ui.readout({ input: "progress" }, { format: "percentage" }),
      ui.ports(ui.textLine("file", { press: ui.file("file", kinds) }), { input: "file" }),
      ui.select("loop", { labels: ["Once", "Loop"] }),
    ];
  },
};
