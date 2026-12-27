import { mkdirSync } from "node:fs";
import { any, boolean, input, instruments, node, number, output, ui, type Table, setting, struct, optional, union, array, typeOf, address } from "@gemma/core";
import { clamp, mediaIn, period, saver as openSaver, wrapped, type Saver } from "@gemma/core/internal.ts";
import { between, media } from "./past.ts";
import { blank, drawn, open, step, type Kept, type Strip, type Take } from "./take.ts";
import { deck, height, type Cut, type Report, type Trim } from "./tape-face.ts";

const longest = 600, largest = 64e6, patience = 0.5, near = 1e-9;
const others = "Tape records numbers, positions, colors and texts. For pictures and sounds there is Save.";
interface Reel { readonly first: unknown; readonly began: number; readonly at: number; readonly kept?: Kept; readonly size: number; readonly strip: Strip }
interface State {
  file: string;
  began: number;
  position: number | null;
  reel: Reel | null;
  held: { readonly value: unknown; readonly strip: Strip; readonly until: number | null } | null;
  full: string | null;
}
const fresh: State = { file: "", began: 0, position: null, reel: null, held: null, full: null };

function hindrance(value: unknown, saver: Saver) {
  if (!typeOf("value")) return "Connect a cable to Value.";
  if (mediaIn(value)) return others;
  return saver.playing ? null : "Press play first. A tape records while the project plays.";
}

const stamp = (seconds: number) => Math.round(seconds * 1e9) / 1e9;
const ending = (seconds: number) => `],"seconds":${stamp(seconds)}}`;

function recorded(reel: Reel, value: unknown, at: number, saver: Saver): Reel {
  if (at <= reel.at) return reel;
  const [kept, text] = step(reel.kept, value);
  const words = (reel.strip.count ? "," : '{"steps":[') + `[${stamp(at)},${text}]`;
  saver.text(words, ending(at + period()), ending);
  return { ...reel, kept, at, size: reel.size + words.length + 8 * kept.numbers.length, strip: drawn(reel.strip, [value]) };
}

function either(a: unknown, b: unknown): unknown {
  if (typeof a === "boolean") return a || b === true;
  if (a === null || b === null || typeof a !== "object" || typeof b !== "object") return a;
  const other = b as Table<unknown>;
  if (Array.isArray(a)) return a.map((item, i) => either(item, other[i] ?? null));
  return Object.fromEntries(Object.entries(a).map(([key, item]) => [key, either(item, other[key] ?? null)]));
}

function played({ times, at: valueAt, switches }: Take, { start, end }: Cut, from: number | null, to: number, loop: boolean) {
  const index = (time: number) => {
    let a = 0, b = times.length;
    while (a + 1 < b) {
      const i = (a + b) >> 1;
      if (times[i] <= time) a = i; else b = i;
    }
    return a;
  };
  const span = end - start, last = index(end - near);
  const spot = (position: number) => {
    const t = clamp(wrapped(position, span, loop) ?? 0, 0, span);
    return start + (loop && t >= span - near ? 0 : t);
  };
  const at = spot(to), first = Math.min(index(at + near), last), next = first + 1;
  let value = valueAt(first);
  if (next <= last && at - times[first] > near) value = between(value, valueAt(next), (at - times[first]) / (times[next] - times[first]));
  if (!switches || from === null || from === to || Math.abs(to - from) > 0.5) return value;
  const low = index(start + near), before = Math.min(index(spot(from) + near), last);
  if (first === before && Math.abs(to - from) < span) return value;
  for (let i = before, steps = 0; steps < last - low; steps++) {
    i += Math.sign(to - from);
    if (i > last) i = low;
    if (i < low) i = last;
    if (i === first) break;
    value = either(value, valueAt(i));
  }
  return value;
}

const cutOf = ({ start, end, of }: Cut & { readonly of: number }, { seconds, count }: Take) => of === count ? { start, end } : { start: 0, end: seconds };

export default node({
  name: "Tape", accent: "#7bbcff",
  description: "Record how a value changes and play it again",
  tags: ["take", "record", "loop", "looper", "recorder", "capture", "motion", "gesture", "automation", "replay", "play", "keyframes", "memory"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <circle cx="5" cy="8" r="3.2"/><circle cx="13" cy="8" r="3.2"/><path d="M5 11.2h8"/>
  </svg>`,
  types: {} as { data: { trim: Trim } },
  saves: true,
  instead: { file: ["value", "record"] },
  settings: {
    recordPressed: setting(boolean(), false),
    trim: setting(struct({ start: number(), end: number(), of: number() }), { start: 0, end: 0, of: 0 }),
  },
  inputs: () => ({
    value: input(optional(union(any(), array(any()))), null, "The value to record."),
    record: input(optional(boolean()), null, "Records while this is on."),
    ...typeOf("progress") === undefined && { time: input(optional(number()), null, "The moment to play, in seconds, instead of running by itself.") },
    progress: input(optional(number()), null, "Where to play, from 0 for the start to 1 for the end, instead of running by itself."),
    ...typeOf("progress") === undefined && { loop: input(boolean({ names: ["Once", "Loop"] }), true, "Whether it starts again after the end.") },
    file: input(address(".json"), "", "The path of the file that keeps the recording."),
  }),
  outputs() {
    if (media(typeOf("value"))) throw others;
    return {
      value: output(typeOf("value") ?? any(), "The recorded value at this moment."),
      duration: output(number(), "How long it lasts, in seconds."),
    };
  },
  execute(given, { tape }: { readonly tape?: State }) {
    const { recordPressed, trim, value = null, record, time, progress } = given, file = given.file ?? "", saver = openSaver();
    const key = saver.turned("key", recordPressed), cable = saver.turned("record", record === true), state = { ...tape ?? fresh };
    const awake = !!file || !!state.reel || !!state.held || key || cable, now = awake ? performance.now() / 1000 : 0;
    if (file !== state.file) Object.assign(state, { file, began: now, position: null, held: null, full: state.held && state.full });
    if (state.reel) {
      let { reel } = state;
      const on = saver.seconds !== null, stops = key || cable === false, at = now - reel.began;
      if (on && !stops) {
        if (at >= longest) state.full = "10 min";
        else reel = state.reel = recorded(reel, value, at, saver);
        if (reel.size >= largest) state.full = "64 MB";
      }
      if (!on || stops || state.full) {
        if (on && at > reel.at) saver.text("", ending(Math.min(at, longest)));
        saver.finish();
        Object.assign(state, { reel: null, held: { value: reel.first, strip: reel.strip, until: null } });
      }
    } else if (key || cable && saver.playing || saver.refused) {
      const trouble = hindrance(value, saver);
      saver.complain(trouble);
      if (!trouble && (key || cable)) {
        mkdirSync("assets", { recursive: true });
        saver.start("assets/tape.json", "file");
        Object.assign(state, { reel: recorded({ first: value, began: now, at: -1, size: 0, strip: blank }, value, 0, saver), held: null, full: null });
      }
    }
    if (state.held && !saver.busy) {
      const until = state.held.until ?? now + patience;
      state.held = now >= until ? null : { ...state.held, until };
    }
    const { reel, held, full } = state;
    if (reel || held || !file) {
      return { value: held ? held.value : value, duration: null, tape: state, shown: { recording: reel && now - reel.began, strip: (reel ?? held)?.strip ?? null, full } };
    }
    const take = open(file), cut = cutOf(trim, take), length = cut.end - cut.start, led = progress !== undefined, loop = !led && given.loop;
    const position = led ? progress === null ? null : clamp(progress) * length : time !== undefined ? time : now - state.began;
    const moment = wrapped(position, length, loop), result = moment === null || position === null ? null : played(take, cut, state.position, position, loop === true);
    return {
      value: result, duration: length, tape: { ...state, position },
      shown: { strip: take.strip, seconds: take.seconds, of: take.count, cut, full, at: moment && clamp(moment, 0, length) },
    };
  },
  actions: {
    trim({ dx, dy, moved, data: { key, cut, seconds, unit, of } }) {
      if (!dx && !dy) return {};
      const least = seconds / of, limits = key === "start" ? { min: 0, max: cut.end - least } : { min: cut.start + least, max: seconds };
      return { trim: { ...cut, of, [key]: moved(cut[key], dx, unit, limits) } };
    },
  },
  display(context, { shown: report = null }: { readonly shown?: Report | null }) {
    const { config, ports, error } = context, file = instruments.sample(context, "file")?.trim();
    const face = deck({
      report, error, file, ejects: !!file && !ports.file.connected, live: ports.value.connected,
      down: config.recordPressed || ports.record.value === true,
    });
    return [
      instruments.mount(face, { value: 25, record: 75, time: 125 }, { value: 50, duration: height - 25 }),
      ui.readout({ input: "progress" }, { format: "percentage" }),
      ui.ports(ui.textLine("file"), { input: "file" }),
      ui.select("loop"),
    ];
  },
});
