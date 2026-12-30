import { all, warn, type Address, type Names, type Sound as SoundValue } from "@gemma/core";
import { kernel, standard, stereo } from "@gemma/core/blocks.ts";
import { asClock, clamp, memo, momentOf, period, soundFile, soundSpan, wrapped, type SoundFile } from "@gemma/core/internal.ts";
import { canvas, field, plate } from "@gemma/ui";

const width = 264, height = 124, rim = 10, foot = 14, middle = 57, reach = 38, columns = 122;

const outline = memo((shape: readonly number[]) => {
  const step = (width - 2 * rim) / columns, place = (k: number, side: number) => `${(rim + k * step).toFixed(1)} ${(middle + side).toFixed(1)}`;
  const peaks = Array.from({ length: columns + 1 }, (_, k) => {
    const from = Math.floor(k * shape.length / (columns + 1)), to = Math.max(from + 1, Math.floor((k + 1) * shape.length / (columns + 1)));
    return Math.max(0.6, reach * Math.min(1, Math.max(...shape.slice(from, to))));
  });
  return "M" + peaks.map((peak, k) => place(k, -peak)).join("L") + "L" + peaks.map((peak, k) => place(k, peak)).reverse().join("L") + "Z";
});

function tape(file: Track | null, position: number | null, loop: boolean | null, ready: boolean) {
  return canvas(width, height, p => {
    p.rect(0, 0, width, height, "glass");
    if (!file) return void p.show(null, 0, 0, width, height);
    const at = wrapped(position, file.seconds, loop);
    if (file.shape.length) p.path(outline(file.shape), "#4f9c89");
    else p.path([[rim, middle], [width - rim, middle]], { stroke: "#4f9c89", width: 1.2 });
    if (loop) p.path(`M${width - 28} 22V16q0-4-4-4H${rim + 4}q-4 0-4 4V23m-3.4-4.4L${rim} 23l3.4-4.4`, { stroke: "hand", width: 1.6 });
    p.circle(width - 14, 14, 5, { fill: ready ? "cable" : "faint", stroke: "#172126" });
    p.show(file.seconds, width / 2, height - 26, width / 2 - rim, 22, { ...file.seconds < 1 ? { unit: "s" } : asClock({}), size: 13, align: "end", color: "quiet" });
    if (at === null || !(file.seconds > 0)) return;
    const part = at / file.seconds, x = rim + (width - 2 * rim) * clamp(part);
    if (part < 1) p.rect(x, 22, width - 4 - x, height - foot - 30, "#14252899");
    p.path([[x, 22], [x, height - foot - 12]], { stroke: part < 0 || part >= 1 ? "quiet" : "bright", width: 1.6 });
    p.show(clamp(at, 0, file.seconds), rim, height - 26, width / 2 - rim, 22, asClock({ size: 13, align: "start" }));
  }).ports({ input: "play", output: "ready", at: 14 / height }).ports({ input: "time", output: "sound", at: middle / height }).ports({ output: "duration", at: 1 - 15 / height });
}

const fade = 240, tolerance = 0.002 * standard;
type Track = Omit<SoundFile, "chunk" | "guard">;
interface Player { track?: Track; cursor?: Cursor; left?: number; play?: boolean | null }
type Reader = NonNullable<ReturnType<typeof soundFile>>;
interface Head { position: number; speed: number }
interface Cursor extends Head {
  clock: number;
  request: number;
  shift: number;
  leaving: (Head & { left: number }) | null;
}

function render(file: Reader, loop: boolean, { position, speed }: Head, count: number, probe = false) {
  const samples = stereo(probe ? 0 : count), { frames, rate, chunk, guard } = file;
  if (!frames || !speed || !count) return samples;
  const ratio = speed * rate / standard, exact = Math.abs(ratio) === 1 && Number.isInteger(position * rate / standard);
  const filter = exact ? null : kernel(ratio), taps = filter?.reach ?? 0;
  let data: Float32Array | null | undefined, edge: Float32Array | undefined, offset = Infinity;
  function index(frame: number) {
    if (frame < offset || frame >= offset + chunk) {
      const k = Math.floor(frame / chunk);
      data = file.window(k, probe);
      offset = k * chunk;
    }
    return frame - offset + guard;
  }
  for (let i = 0; i < count; i++) {
    let at = (position + i * speed) * rate / standard;
    if (loop) at = wrapped(at, frames);
    if (at < 0 || at >= frames) continue;
    const local = index(at);
    if (!data) return null;
    if (!filter) {
      if (probe) continue;
      samples[i * 2] = data[2 * local];
      samples[i * 2 + 1] = data[2 * local + 1];
    } else if (local >= taps - 1 && local + taps < chunk + 2 * guard && (!loop || at >= taps - 1 && at + taps < frames)) {
      if (!probe) filter.sample(data, local, samples, 2 * i);
    } else {
      edge ??= stereo(2 * taps);
      const first = Math.floor(at) - taps + 1;
      for (let j = 0; j < 2 * taps; j++) {
        const frame = loop ? wrapped(first + j, frames) : first + j;
        if (frame < 0 || frame >= frames) edge[j * 2] = edge[j * 2 + 1] = 0;
        else {
          const k = index(frame);
          if (!data) return null;
          edge[j * 2] = data[2 * k];
          edge[j * 2 + 1] = data[2 * k + 1];
        }
      }
      if (!probe) filter.sample(edge, at - first, samples, 2 * i);
    }
  }
  return samples;
}

function ahead({ frames, rate, chunk, ahead }: Reader, loop: boolean, { position, speed }: Head) {
  const at = position * rate / standard;
  if (!speed || !loop && speed > 0 && at >= frames) return;
  const here = Math.floor((loop ? wrapped(at, frames) : at) / chunk), end = Math.ceil(frames / chunk);
  for (const index of [here, here + Math.sign(speed)]) {
    const k = loop ? wrapped(index, end) : index;
    if (k >= 0 && k < end) ahead(k);
  }
}

function follow(file: Reader, loop: boolean, time: number, span: ReturnType<typeof soundSpan>, silent: boolean, last?: Cursor, startHere = false) {
  const { first, live } = span, clock = performance.now() * standard / 1000;
  const before = startHere && span.playing ? Math.max(0, span.count - Math.round(standard * period())) : 0;
  const count = span.count - before;
  const request = time * standard, length = file.frames * standard / file.rate;
  if (!Number.isFinite(request)) throw "Time is too far from the start.";
  const distance = (d: number) => loop && length ? d - Math.round(d / length) * length : d;
  const elapsed = last ? clock - last.clock : 0;
  let speed = last?.speed ?? 1;
  if (last && elapsed > 0) {
    const step = request - last.request, expected = elapsed * speed;
    const around = expected + distance(step - expected);
    speed = (step && Math.abs(around - expected) < tolerance ? around : step) / elapsed;
    if (Math.abs(speed - 1) < 1e-8) speed = 1;
    if (Math.abs(speed + 1) < 1e-8) speed = -1;
    if (Math.abs(speed) > 8 + 1e-8) speed = !live && !request && last.request > 0 ? 1 : 0;
  }
  const shift = startHere ? first + before - clock : last?.shift ?? 0;
  const start = startHere ? request : request + (first - clock - shift) * speed, gap = last ? distance(start - last.position) : 0;
  let leaving = last?.leaving ?? null, position = start, step = speed;
  if (!speed) leaving = null;
  else if (last && last.speed) {
    if (Math.abs(gap) > tolerance) leaving = { position: last.position, speed: last.speed, left: fade };
    else if (Math.abs(gap) > 1e-6 && count) {
      position -= gap;
      step += gap / Math.max(count, tolerance);
    }
  }
  if (Math.abs(position - Math.round(position)) < 1e-6) position = Math.round(position);
  let samples = render(file, loop, { position, speed: step }, count);
  if (before && samples) {
    const block = stereo(span.count);
    block.set(samples, 2 * before);
    samples = block;
  }
  if (silent) leaving = null;
  if (leaving) {
    const n = Math.min(count, leaving.left), old = render(file, loop, leaving, n);
    if (samples) for (let i = 0; i < 2 * n; i++) samples[i] += ((old?.[i] ?? 0) - samples[i]) * (leaving.left - 1 - (i >> 1)) / fade;
    leaving = n === leaving.left ? null : { ...leaving, position: leaving.position + n * leaving.speed, left: leaving.left - n };
  }
  return { samples, cursor: { clock, request, shift, position: position + count * step, speed, leaving } };
}

type Row = {
  /** The path of the sound file. */
  file: Address<"audio/*"> | null;
  /** The moment to play, in seconds, instead of running by itself. */
  time?: number | null;
  /** Off prepares Time in silence, turning on plays from that exact sample. */
  play?: boolean | null;
  /** Whether it starts again after the end. */
  loop: boolean & Names<["Once","Loop"]> | null;
};

type Result = {
  /** The sound of the file. */
  sound: SoundValue | null;
  /** On when all samples needed to play from this time are buffered. */
  ready: boolean | null;
  /** How long it lasts, in seconds. */
  duration: number | null;
};

export default class Sound {
  static meta = {
    name: "Sound", accent: "#f0a35e",
    description: "The sound of a file, such as an MP3, a WAV or a film",
    tags: ["audio", "song", "sample", "clip", "file", "wav", "music", "flac", "mp3", "aac", "ogg", "opus", "loop", "open", "import", "load", "player", "film", "movie", "video", "mp4"],
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round">
      <path d="M2 7.6v2.8M4.8 5v8M7.6 2.6v12.8M10.4 6v6M13.2 3.8v10.4M16 7.6v2.8"/>
    </svg>`,
  };
  private players: Player[] = [];
  play?: boolean;
  file: Address<"audio/*"> = "";
  loop: boolean & Names<["Once","Loop"]> = true;

  execute(given: readonly Row[]): Result[] {
    this.players.length = given.length;
    return given.map(({ file: path, time, loop, play }, index) => {
      const last = this.players[index] ?? {}, waiting = play === false, start = play === true && last.play === false;
      const player: Player = { play };
      this.players[index] = player;
      if (!path?.trim()) return { sound: null, ready: false, duration: null };
      const span = soundSpan(standard), { first, count } = span;
      const file = soundFile(path, waiting || start, index);
      if (!file) return { sound: null, ready: false, duration: null };
      const { rate, frames, seconds: duration, shape, stamp } = file;
      player.track = { rate, frames, seconds: duration, shape, stamp };
      if (file.warning) warn(file.warning);
      if (time === null || loop === null || play === null) return { sound: null, ready: false, duration };
      const at = time === undefined ? first : time * standard;
      const inside = !!frames && (loop || at >= 0 && at < frames * standard / rate);
      const buffered = () => {
        const frames = waiting && time !== undefined && span.playing ? 0 : count;
        return inside && !!render(file, loop, { position: at, speed: 1 }, Math.max(frames, Math.ceil(standard * period())), true);
      };
      if (waiting) return { duration, ready: buffered(), sound: { samples: stereo(count), rate: standard } };
      const { cursor: previous, left = 0 } = stamp === last.track?.stamp && !start ? last : {};
      const { samples, cursor } = time === undefined
        ? { samples: render(file, loop, { position: first, speed: 1 }, count), cursor: null }
        : follow(file, loop, time, span, left === fade, previous, start);
      ahead(file, loop, cursor ?? { position: first + count, speed: 1 });
      player.cursor = cursor ?? undefined;
      if (!samples) {
        player.left = fade;
        if (file.trouble) warn(file.trouble);
        return { sound: null, ready: false, duration };
      }
      const ready = count && cursor?.speed !== 0 ? inside : buffered();
      for (let i = 0; i < 2 * Math.min(count, left); i++) samples[i] *= (fade - left + (i >> 1)) / fade;
      player.left = Math.max(0, left - count);
      return { duration, ready, sound: { samples, rate: standard } };
    });
  }

  display({ file, time, loop }: Row) {
    const { outputs, index } = all<Sound>(), { ready, duration } = outputs[index] ?? {};
    const track = this.players[index]?.track ?? null;
    return plate(tape(file && duration != null ? track : null, file && track ? momentOf({ time }) : null, loop, !!ready), field("file"), field("loop"));
  }
}
