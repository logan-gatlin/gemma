import { mkdirSync } from "node:fs";
import { type Address, type Names, type Table } from "@gemma/core";
import { clamp, mediaIn, period, plugged, received, saver as openSaver, wrapped, internal, nodeError, typeOf, type Saver } from "@gemma/core/internal.ts";
import { field, plate, readout } from "@gemma/ui";
import { between, media } from "./past.ts";
import { blank, drawn, open, step, type Kept, type Strip, type Take } from "./take.ts";
import { deck, type Cut, type Report } from "./recorder-face.ts";

const longest = 600, largest = 64e6, patience = 0.5, near = 1e-9;
const others = "Value Recorder keeps numbers, positions, colors and texts. For pictures and sounds there is Save.";
interface Reel { readonly first: unknown; readonly began: number; readonly at: number; readonly kept?: Kept; readonly size: number; readonly strip: Strip }
interface Recorder {
  file: string;
  began: number;
  position: number | null;
  reel: Reel | null;
  held: { readonly value: unknown; readonly strip: Strip; readonly until: number | null } | null;
  full: string | null;
  shown?: Report;
}
const fresh: Recorder = { file: "", began: 0, position: null, reel: null, held: null, full: null };

function hindrance(value: unknown, saver: Saver) {
  if (!plugged("value") || value === undefined) return "Connect a cable to Value.";
  if (mediaIn(value)) return others;
  return saver.playing ? null : "Press play first. Recording works while the project plays.";
}

const stamp = (seconds: number) => Math.round(seconds * 1e9) / 1e9;
const ending = (seconds: number) => `],"seconds":${stamp(seconds)}}`;

function recorded(reel: Reel, value: unknown, at: number, saver: Saver): Reel {
  if (at <= reel.at) return reel;
  const [kept, text] = step(reel.kept, value);
  if (!reel.kept) {
    mkdirSync("assets", { recursive: true });
    saver.start("assets/recording.json", "file");
  }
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

type Row<T> = {
  /** The value to record. */
  value?: T;
  /** Records while this is on. */
  record?: boolean;
  /** The moment to play, in seconds, instead of running by itself. */
  time?: number;
  /** Where to play, from 0 for the start to 1 for the end, instead of running by itself. */
  progress?: number;
  /** Whether it starts again after the end. */
  loop: boolean & Names<["Once", "Loop"]>;
  /** The path of the file that keeps the recording. */
  file: Address<".json">;
};

type Result<T> = {
  /** The recorded value at this moment. */
  value: T;
  /** How long it lasts, in seconds. */
  duration: number | undefined;
};

export default class ValueRecorder<T> {
  static meta = {
    name: "Value Recorder", accent: "#7bbcff",
    description: "Record how a value changes and play it again",
    tags: ["tape", "take", "record", "loop", "looper", "recorder", "capture", "motion", "gesture", "automation", "replay", "play", "keyframes", "memory"],
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <circle cx="5" cy="8" r="3.2"/><circle cx="13" cy="8" r="3.2"/><path d="M5 11.2h8"/>
    </svg>`,
  };
  static [internal] = { saves: true, instead: { file: ["value", "record"] } };
  trim = { start: 0, end: 0, of: 0 };
  private recorder = { ...fresh };
  private pressed = false;
  private pending = false;
  loop: boolean & Names<["Once", "Loop"]> = true;
  file: Address<".json"> = "";

  execute(row: Row<T>): Result<T> | undefined {
    if (media(typeOf("value"))) throw others;
    const { trim, recorder: state } = this, { value, record, time, progress, file } = row, saver = openSaver();
    const pressed = this.pending || this.pressed;
    this.pending = false;
    const change = saver.trigger(pressed, record, file, () => hindrance(value, saver));
    const awake = !!file || !!state.reel || !!state.held || change, now = awake ? performance.now() / 1000 : 0;
    if (file !== state.file) Object.assign(state, { file, began: now, position: null, held: null, full: state.held && state.full });
    if (state.reel) {
      let { reel } = state;
      const on = saver.seconds !== null, stops = change === "stop", at = now - reel.began;
      if (on && !stops && value !== undefined) {
        if (at >= longest) state.full = "10 min";
        else reel = state.reel = recorded(reel, value, at, saver);
        if (reel.size >= largest) state.full = "64 MB";
      }
      if (!on || stops || state.full) {
        if (on && at > reel.at) saver.text("", ending(Math.min(at, longest)));
        saver.finish();
        Object.assign(state, { reel: null, held: { value: reel.first, strip: reel.strip, until: null } });
      }
    } else if (change === "start") {
      Object.assign(state, { reel: recorded({ first: value, began: now, at: -1, size: 0, strip: blank }, value, 0, saver), held: null, full: null });
    }
    if (state.held && !saver.busy) {
      const until = state.held.until ?? now + patience;
      state.held = now >= until ? null : { ...state.held, until };
    }
    const { reel, held, full } = state;
    if (reel || held || !file) {
      state.shown = { recording: reel && now - reel.began, strip: (reel ?? held)?.strip ?? null, full };
      if (!held && value === undefined) return;
      return { value: held ? held.value as T : value as T, duration: undefined };
    }
    const take = open(file), cut = cutOf(trim, take), length = cut.end - cut.start, led = progress !== undefined, loop = !led && row.loop;
    const position = led ? clamp(progress) * length : time ?? now - state.began;
    const moment = wrapped(position, length, loop), result = played(take, cut, state.position, position, loop);
    state.position = position;
    state.shown = { strip: take.strip, seconds: take.seconds, of: take.count, cut, full, at: moment && clamp(moment, 0, length) };
    return { value: received("value", result) as T, duration: length };
  }

  display({ file, record, progress }: Partial<Row<T>>) {
    const { shown } = this.recorder;
    const press = (held: boolean) => {
      if (held && !this.pressed) this.pending = true;
      this.pressed = held;
    };
    const panel = deck({ shown, error: nodeError() }, file?.trim(), this.pressed || record === true, this.trim, press);
    const face = plate(
      panel,
      readout(progress ?? null, { unit: "%" }).ports({ input: "progress" }),
      field("file"), progress === undefined && field("loop"),
    );
    return progress === undefined ? face : face.hide("time").hide("loop");
  }
}
