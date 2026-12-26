import { gp, input, instruments, node, number, output, ui, type Tools, setting, struct } from "@gemma/core";
import { wrapped } from "@gemma/core/internal.ts";

const width = 236, height = 118, left = 13, span = width - 2 * left, crest = 32, foot = 76, shelf = 86;
const pause = 2, slowest = 20, fastest = 300, longest = 64;
const wrap = (n: number, size: number) => wrapped(Math.round(n * 1e9) / 1e9, size);

function measure(beat: number | null, bar: number | null, length: number | null, beats: number | null) {
  const { mint, low, dim, grid } = instruments;
  return instruments.face(width, height, p => {
    p.well(0, 0, width, height);
    if (beats === null) return p.note("—");
    const cell = span / beats, current = bar === null ? null : Math.min(beats - 1, Math.floor(bar)), at = (i: number) => left + i * cell;
    const ramp = (i: number) => `M${at(i)} ${foot}L${at(i + 1)} ${crest}V${foot}`, wide = Math.max(cell, 20);
    p.span(left, 17, left + wide, 17, low);
    for (const x of [left, left + wide]) p.line(x, 12, x, 22, low, 1.2);
    if (length === null) p.text("—", left + wide + 9, 21.5, dim, 13, "start");
    else p.number(length, { x: left + wide + 9, y: 17, width: 90, size: 14, unit: "s", digits: 4, align: "start" });
    let ramps = "", marks = "";
    for (let i = 0; i < beats; i++) if (i !== current) ramps += ramp(i);
    for (let i = 0; i <= beats; i++) marks += `M${at(i)} ${shelf + 11}v${beats <= 16 || i % 4 === 0 ? 4 : 2}`;
    p.path(ramps, grid, 1.6);
    p.path(marks, low, 1);
    p.draw.rect(left, shelf, span, 8, { radius: 2, fill: "#364d50" });
    for (let i = 0; i <= beats; i += beats <= 8 ? 1 : beats <= 16 ? 2 : beats <= 32 ? 4 : 8) p.text(String(i), at(i), shelf + 25, low, 10);
    if (current === null || bar === null || beat === null) return;
    const x = left + bar * cell, y = foot - (foot - crest) * beat;
    p.draw.rect(left, shelf, Math.max(1, x - left), 8, { radius: 2, fill: mint });
    p.draw.path(`M${at(current)} ${foot}L${x} ${y}V${foot}Z`, { fill: mint + "38" });
    p.path(ramp(current), mint + "80", 1.6);
    p.trace(`M${at(current)} ${foot}L${x} ${y}`, mint, 2.4);
    p.line(x, y, x, shelf + 8, mint + "90", 1.2);
    p.draw.circle(x, y, 4.4, { fill: "#eafff4" });
  });
}

const pad = (beat: number | null) => ({ draw, text }: Tools, x: number, y: number, ink: string) => {
  const { blend } = gp, left = x - 21, light = beat === null ? 0 : (1 - beat) ** 2;
  for (const [r, share] of [[19, 0.3], [13.5, 0.6]] as const) draw.circle(left, y, r, { stroke: blend("#c9c6b8", "#da4137", light * share), strokeWidth: 1.8 });
  draw.circle(left, y, 8, { fill: blend("#6f716c", "#e8432f", light) });
  text("Tap", x + 9, y + 5, ink, 14, "start");
};

export default node({
  name: "Tempo", accent: "#ffbc73",
  description: "Count beats and bars. Tap along to set the tempo",
  tags: ["bpm", "beat", "bar", "measure", "metronome", "tap", "rhythm", "music", "sync", "time signature", "clock", "loop", "step", "sequencer"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M6.4 2h5.2l3 14H3.4zM4.4 11.6h9.2M9 11.4L14.6 4"/>
  </svg>`,
  types: {} as { state: { first: number; tempo: number; at: number; count: number } },
  remembers: true,
  settings: {
    first: setting(number(), 0),
    taps: setting(struct({ count: number(), last: number(), sum: number(), lean: number(), tempo: number() }), { count: 0, last: 0, sum: 0, lean: 0, tempo: 0 }),
  },
  inputs: {
    tempo: input(number({ span: [slowest, fastest], unit: "BPM" }), 120, "How many beats there are in a minute."),
    beatsPerBar: input(number({ min: 1, max: longest, step: 1 }), 4, "How many beats make a bar."),
  },
  outputs: {
    beatPhase: output(number(), "How far the present beat has come, from 0 to 1."),
    barPosition: output(number(), "How far the present bar has come, counted in beats."),
    beatDuration: output(number(), "How long a beat lasts, in seconds."),
  },
  execute({ inputs: { tempo, beatsPerBar }, config: { first }, previous, saveState }) {
    if (tempo === null || beatsPerBar === null) return null;
    const at = performance.now() / 1000, old = previous?.state, known = old?.first === first;
    const count = known ? old.count + (at - old.at) * old.tempo / 60 : (at - first) * tempo / 60;
    if (!known || old.tempo !== tempo) saveState({ first, tempo, at, count });
    return { beatPhase: wrap(count, 1), barPosition: wrap(count, Math.round(beatsPerBar)), beatDuration: tempo > 0 ? 60 / tempo : null };
  },
  actions: {
    tap({ config: { taps, tempo: set }, connected }) {
      const at = performance.now() / 1000, since = at - taps.last;
      if (!taps.count || taps.tempo !== set || since < 0 || since > pause) return { first: at, taps: { count: 1, last: at, sum: at, lean: 0, tempo: set } };
      if (!since) return {};
      const n = taps.count + 1, sum = taps.sum + at, lean = taps.lean + taps.count * at, middle = taps.count / 2;
      const next = { count: n, last: at, sum, lean, tempo: set };
      if (connected.includes("tempo")) return { taps: next };
      const measured = Math.max(slowest, Math.min(fastest, 5 * n * (n * n - 1) / (lean - middle * sum)));
      const whole = Math.round(measured), unsure = measured ** 2 / (600 * n ** 1.5);
      const tempo = Math.abs(measured - whole) < unsure ? whole : Number(measured.toFixed(1));
      return { first: sum / n - middle * 60 / tempo, taps: { ...next, tempo }, tempo };
    },
  },
  display(context) {
    const beats = instruments.sample(context, "beatsPerBar"), { beatPhase, barPosition, beatDuration } = context.outputs;
    return [
      instruments.mount(ui.fixed(width, height, measure(beatPhase, barPosition, beatDuration, beats && Math.round(beats))), {},
        { beatDuration: 17, beatPhase: 55, barPosition: shelf + 9 }),
      instruments.springKeys([[ui.action("tap"), pad(beatPhase), false, { joins: pause }]], { width, height: 58 }),
      instruments.encoder(context, "tempo", { min: 0, step: 1 }),
      ui.number("beatsPerBar"),
    ];
  },
});
