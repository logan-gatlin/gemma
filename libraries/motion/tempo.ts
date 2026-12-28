import { address, boolean, choice, delta, gp, input, node, number, optional, output, setting, struct, typeOf } from "@gemma/core";
import { canvas, field, plate } from "@gemma/ui";
import { dial } from "./dial.ts";
import { clamp, deliver, type MidiClock, midiClock, nodeId, rises, sendClock, wrapped } from "@gemma/core/internal.ts";

const width = 236, height = 154, left = 14, span = width - 2 * left, crest = 44, foot = 102, shelf = 115;
const pause = 2, slowest = 20, fastest = 300, longest = 64;
interface Memory {
  readonly wire?: string;
  readonly beat?: boolean | null;
  readonly since?: { readonly first: number; readonly tempo: number; readonly at: number; readonly count: number; readonly phase: number };
}

function measure(beat: number | null, bar: number | null, length: number | null, beats: number | null) {
  return canvas(width, height, p => {
    p.rect(0, 0, width, height, "glass");
    if (!beats) return void p.show(null, 0, 0, width, height);
    const cell = span / beats, current = bar === null ? null : Math.min(beats - 1, Math.floor(bar)), at = (i: number) => left + i * cell;
    const ramp = (i: number) => `M${at(i)} ${foot}L${at(i + 1)} ${crest}V${foot}`;
    const end = at(1), room = width - end - 20;
    p.path(`M${left} 9v12M${left} 15H${end}M${end} 9v12`, { stroke: "quiet", width: 1.2 });
    p.show(length, room > 70 ? end + 8 : left, room > 70 ? 1 : 13, room > 70 ? room : span, 32, { size: 16, unit: "s", align: room > 70 ? "start" : "center" });
    let ramps = "", marks = "";
    for (let i = 0; i < beats; i++) if (i !== current) ramps += ramp(i);
    for (let i = 0; i <= beats; i++) marks += `M${at(i)} ${shelf + 11}v${beats <= 16 || i % 4 === 0 ? 4 : 2}`;
    if (ramps) p.path(ramps, { stroke: "faint", width: 1.4, opacity: 0.6 });
    p.path(marks, { stroke: "quiet" });
    p.rect(left, shelf, span, 8, { radius: 2, fill: "faint" });
    for (let i = 0; i <= beats; i += beats <= 8 ? 1 : beats <= 16 ? 2 : beats <= 32 ? 4 : 8)
      p.show(String(i), at(i), shelf + 25, undefined, undefined, { color: "quiet", size: 11 });
    if (current === null || bar === null || beat === null) return;
    const x = left + bar * cell, y = foot - (foot - crest) * beat;
    p.rect(left, shelf, Math.max(1, x - left), 8, { radius: 2, fill: "cable" });
    p.path(`M${at(current)} ${foot}L${x} ${y}V${foot}Z`, { fill: "cable", opacity: 0.22 });
    p.path(ramp(current), { stroke: "cable", width: 1.6, opacity: 0.5 });
    p.path([[at(current), foot], [x, y]], { stroke: "cable", width: 2.4, glow: 3 });
    p.path([[x, y], [x, shelf + 8]], { stroke: "cable", opacity: 0.55 });
    p.circle(x, y, 4.4, "bright");
  }).ports({ output: "beatDuration", at: 20 / height }).ports({ output: "beatPhase", at: 72 / height }).ports({ output: "barPosition", at: 122 / height });
}

function pad(beat: number | null) {
  return canvas(width, 56, p => {
    const x = width / 2 - 21, light = beat === null ? 0 : (1 - beat) ** 2;
    p.rect(0, 0, width, 56, "key");
    for (const [r, share] of [[19, 0.3], [13.5, 0.6]]) p.circle(x, 27, r, { stroke: gp.blend("#c9c6b8", "#da4137", light * share), width: 1.8 });
    p.circle(x, 27, 8, gp.blend("#6f716c", "#e8432f", light));
    p.show("Tap", x + 47, 27, undefined, undefined, { size: 16 });
  });
}

function receiver(state: string, bpm: number | null, phase: number | null) {
  return canvas(width, 56, p => {
    p.rect(0, 0, width, 56, "glass");
    const light = state === "Playing" && phase !== null ? (1 - phase) ** 2 : 0;
    p.circle(18, 28, 5, { fill: gp.blend("#6f716c", "#e8432f", light), glow: light * 2 });
    p.show(state, 31, 0, 77, 56, { align: "start", color: state === "Playing" ? "bright" : "quiet", size: 14 });
    p.show(bpm === null ? null : Number(bpm.toFixed(1)), 111, 0, width - 124, 56, { align: "end", unit: "BPM", size: 20 });
  });
}

function position(beats: number | null, beatsPerBar: number | null, beatDuration: number | null) {
  return { beatPhase: wrapped(beats, 1), barPosition: wrapped(beats, beatsPerBar && Math.floor(beatsPerBar)), beatDuration, beats };
}

function reading(clock: MidiClock | null, beatsPerBar: number | null) {
  const { beats = null, duration = null, state = "Waiting" } = clock ?? {};
  return { ...position(beats, beatsPerBar, duration), bpm: duration ? 60 / duration : null, state };
}

export default node({
  name: "Tempo", accent: "#ffbc73",
  description: "Count beats and bars. Tap along, follow MIDI clock or send it on the next bar",
  tags: ["bpm", "beat", "bar", "measure", "metronome", "tap", "rhythm", "music", "sync", "MIDI", "transport", "time signature", "clock", "loop", "step", "sequencer"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M6.4 2h5.2l3 14H3.4zM4.4 11.6h9.2M9 11.4L14.6 4"/>
  </svg>`,
  settings: {
    source: setting(choice("Local", "MIDI In", "MIDI Out"), "Local"),
    send: setting(address("midi:", { save: true }), "", "Start on the next bar and send 24 clock ticks per beat while Gemma plays."),
    receive: setting(address("midi:"), "", "Follow the clock, transport and song position from this MIDI input. Hold the count if the ticks stop."),
    first: setting(number(), 0),
    taps: setting(struct({ count: number(), last: number(), sum: number(), lean: number(), tempo: number() }), { count: 0, last: 0, sum: 0, lean: 0, tempo: 0 }),
  },
  inputs: ({ source }) => ({
    ...source !== "MIDI In" && {
      tempo: input(number({ span: [slowest, fastest], unit: "BPM" }), 120, "How many beats there are in a minute."),
      beat: input(optional(boolean()), null, "Moves the nearest beat here each time this turns on."),
    },
    beatsPerBar: input(number({ min: 1, max: longest, step: 1 }), 4, "How many beats make a bar."),
  }),
  outputs: ({ source }) => ({
    beatPhase: output(number(), "How far the present beat has come, from 0 to 1."),
    barPosition: output(number(), "How far the present bar has come, counted in beats."),
    beatDuration: output(number(), "How long a beat lasts, in seconds."),
    beats: output(number(), "How many beats have passed since the first beat, including the part of the current beat."),
    ...source === "MIDI In" && {
      bpm: output(number({ unit: "BPM" }), "The tempo measured from the MIDI clock.", { label: "BPM" }),
      pulse: output(boolean(), "On for one frame at the start of each beat."),
    },
  }),
  execute({ tempo, beat, beatsPerBar, first, source, receive, send }, { since, ...last }: Memory) {
    const wire = source === "MIDI Out" && tempo != null && tempo > 0 && beatsPerBar !== null ? send : "";
    if (last.wire && last.wire !== wire) sendClock(last.wire, null);
    if (source === "MIDI In") {
      const clock = receive ? midiClock(receive) : null;
      const strikes = clock?.events?.filter(event => event.pulse) ?? [], pulse = strikes.length > 0;
      if (pulse) deliver("", strikes.flatMap(() => [{ pulse: false }, { pulse: true }]));
      return { ...reading(clock, beatsPerBar), pulse };
    }
    if (tempo == null || beatsPerBar === null) return null;
    const at = performance.now() / 1000, known = since?.first === first;
    const free = known ? since.count + (at - since.at) * since.tempo / 60 : (at - first) * tempo / 60, near = Math.round(free);
    const count = rises({ beat }, last, "beat") ? clamp(free, near, near + delta() * tempo / 60) : free;
    const beats = Math.round(count * 1e9) / 1e9;
    const base = known && since.tempo === tempo && count === free ? since : { first, tempo, at, count, phase: known && count === free ? since.phase : at };
    if (wire) sendClock(wire, {
      zero: base.at - base.count * 60 / tempo, duration: 60 / tempo, bar: Math.floor(beatsPerBar), phase: nodeId() + "/" + base.phase,
    });
    return {
      ...position(beats, beatsPerBar, tempo > 0 ? 60 / tempo : null),
      since: base, wire,
    };
  },
  display({ beatsPerBar, taps, tempo: set = null, source }, last) {
    const { state, bpm = null, beatPhase = null, barPosition = null, beatDuration = null } =
      source === "MIDI In" && last.clock !== undefined ? reading(last.clock, beatsPerBar) : last;
    const panel = measure(beatPhase, barPosition, beatDuration, beatsPerBar && Math.floor(beatsPerBar));
    const mode = field("source", { label: "" });
    if (source === "MIDI In") return plate(
      panel, receiver(state ?? "Waiting", bpm, beatPhase).ports({ output: "beats" }).ports({ output: "pulse", at: 0.2 }).ports({ output: "bpm", at: 0.8 }),
      field("beatsPerBar"), mode, field("receive", { label: "" }),
    );
    const wired = !!typeOf("tempo");
    const tap = () => {
      const at = performance.now() / 1000, since = at - taps.last, speed = wired || set === null ? taps.tempo : set;
      if (!taps.count || taps.tempo !== speed || since < 0 || since > pause) return { first: at, taps: { count: 1, last: at, sum: at, lean: 0, tempo: speed } };
      if (!since) return {};
      const n = taps.count + 1, sum = taps.sum + at, lean = taps.lean + taps.count * at, middle = taps.count / 2;
      const next = { count: n, last: at, sum, lean, tempo: speed };
      if (wired) return { taps: next };
      const measured = Math.max(slowest, Math.min(fastest, 5 * n * (n * n - 1) / (lean - middle * sum)));
      const whole = Math.round(measured), unsure = measured ** 2 / (600 * n ** 1.5);
      const tempo = Math.abs(measured - whole) < unsure ? whole : Number(measured.toFixed(1));
      return { first: sum / n - middle * 60 / tempo, taps: { ...next, tempo }, tempo };
    };
    return plate(
      panel,
      pad(beatPhase).id("tap").cursor("pointer").onPress({ first: () => tap().first, taps: () => tap().taps, tempo: () => tap().tempo }, { joins: pause }).ports({ input: "beat", output: "beats" }),
      dial("tempo", set, [slowest, fastest], 1, width),
      field("beatsPerBar"), mode, source === "MIDI Out" && field("send", { label: "" }),
    );
  },
});
