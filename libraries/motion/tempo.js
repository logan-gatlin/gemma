import { gp, input, instruments, number, ui } from "@gemma/core";

const width = 236, height = 118, left = 13, span = width - 2 * left, crest = 32, foot = 76, shelf = 86, plate = 58;
const pause = 2, slowest = 20, fastest = 300, longest = 64;
const untapped = { count: 0, last: 0, sum: 0, lean: 0 };
const now = () => performance.now() / 1000;
const wrap = (n, size) => (Math.round(n * 1e9) / 1e9 % size + size) % size;
const barOf = beats => Math.max(1, Math.min(longest, Math.round(beats)));

function measure(beat, bar, length, beats) {
  const { mint, low, dim, grid } = instruments;
  return instruments.face(width, height, p => {
    p.well(0, 0, width, height);
    if (beats === null) return p.note("—");
    const cell = span / beats, current = bar === null ? null : Math.min(beats - 1, Math.floor(bar)), at = i => left + i * cell;
    const ramp = i => `M${at(i)} ${foot}L${at(i + 1)} ${crest}V${foot}`, wide = Math.max(cell, 20);
    p.span([left, 17], [left + wide, 17], low);
    for (const x of [left, left + wide]) p.line(x, 12, x, 22, low, 1.2);
    if (length === null) p.text(left + wide + 9, 21.5, "—", dim, 13, "start");
    else p.number(length, { x: left + wide + 9, y: 17, width: 90, size: 14, unit: "s", digits: 4, align: "start" });
    let ramps = "", marks = "";
    for (let i = 0; i < beats; i++) if (i !== current) ramps += ramp(i);
    for (let i = 0; i <= beats; i++) marks += `M${at(i)} ${shelf + 11}v${beats <= 16 || i % 4 === 0 ? 4 : 2}`;
    p.path(ramps, grid, 1.6);
    p.path(marks, low, 1);
    p.draw.rect(left, shelf, span, 8, { radius: 2, fill: "#364d50" });
    for (let i = 0; i <= beats; i += beats <= 8 ? 1 : beats <= 16 ? 2 : beats <= 32 ? 4 : 8) p.text(at(i), shelf + 25, String(i), low, 10);
    if (current === null) return;
    const x = left + bar * cell, y = foot - (foot - crest) * beat;
    p.draw.rect(left, shelf, Math.max(1, x - left), 8, { radius: 2, fill: mint });
    p.draw.path(`M${at(current)} ${foot}L${x} ${y}V${foot}Z`, { fill: mint + "38" });
    p.path(ramp(current), mint + "80", 1.6);
    p.trace(`M${at(current)} ${foot}L${x} ${y}`, mint, 2.4);
    p.line(x, y, x, shelf + 8, mint + "90", 1.2);
    p.draw.circle(x, y, 4.4, { fill: "#eafff4" });
  });
}

function pad(beat) {
  const { linear, blend } = gp, x = width / 2 - 21, y = (plate - 9) / 2, light = beat === null ? 0 : (1 - beat) ** 2;
  const bed = instruments.face(width, plate, ({ draw }) => {
    draw.rect(0, 0, width, plate, { radius: 8, fill: linear("#727b7e", "#ffffff") });
    draw.rect(1, 1, width - 2, plate - 2, { radius: 7, fill: "#24292c" });
  });
  const cap = instruments.face(width - 6, plate - 6, ({ draw, text }) => {
    draw.rect(0, 0, width - 6, plate - 6, { radius: 5, fill: "#a9a89c" });
    draw.rect(0, 0, width - 6, plate - 10, { radius: 5, fill: linear("#fffef8", "#dedccf"), stroke: "#ffffff", strokeWidth: 0.8 });
    for (const [r, share] of [[19, 0.3], [13.5, 0.6]]) draw.circle(x, y, r, { stroke: blend("#c9c6b8", "#da4137", light * share), strokeWidth: 1.8 });
    draw.circle(x, y, 8, { fill: blend("#6f716c", "#e8432f", light) });
    text(x + 30, y + 5, "Tap", instruments.ink, 14, "start");
  });
  return ui.fixed(width, plate, gp.div().relative().size(width, plate).child(bed)
    .child(gp.div().absolute().left(3).top(2).size(width - 6, plate - 6).cursor("pointer").active({ inset: { top: "4px" } }).onPress({ ...ui.action("tap"), joins: pause }).child(cap)));
}

export default {
  name: "Tempo", accent: "#ffbc73",
  description: "Count beats and bars. Tap along to set the tempo",
  tags: ["bpm", "beat", "bar", "measure", "metronome", "tap", "rhythm", "music", "sync", "time signature", "clock", "loop", "step", "sequencer"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M6.4 2h5.2l3 14H3.4zM4.4 11.6h9.2M9 11.4L14.6 4"/>
  </svg>`,
  stateful: true,
  config: { first: 0, taps: untapped },
  inputs: { tempo: input(number(), 120), beats: input(number(), 4) },
  outputs: { beat: number(), bar: number(), length: number() },
  labels: { inputs: { beats: "Beats per bar" }, outputs: { length: "Beat length" } },
  execute({ inputs: { tempo, beats }, config: { first }, connected, previous, saveState }) {
    if (tempo === null || beats === null) return null;
    const at = now(), wired = connected.includes("tempo"), old = previous?.state, known = wired && old?.first === first;
    const count = known ? old.count + (at - old.at) * old.tempo / 60 : (at - first) * tempo / 60;
    if (!wired) saveState(null);
    else if (!known || old.tempo !== tempo) saveState({ first, tempo, at, count });
    return { beat: wrap(count, 1), bar: wrap(count, barOf(beats)), length: tempo > 0 ? 60 / tempo : null };
  },
  edited({ before, config: { tempo } }) {
    if (tempo === before.tempo) return {};
    const at = now();
    return { first: at - (at - before.first) * before.tempo / tempo, taps: untapped };
  },
  actions: {
    tap({ config: { taps }, connected }) {
      const at = now(), since = at - taps.last;
      if (!taps.count || since < 0 || since > pause) return { first: at, taps: { count: 1, last: at, sum: at, lean: 0 } };
      if (!since) return {};
      const n = taps.count + 1, sum = taps.sum + at, lean = taps.lean + taps.count * at, middle = taps.count / 2;
      const next = { count: n, last: at, sum, lean };
      if (connected.includes("tempo")) return { taps: next };
      const measured = Math.max(slowest, Math.min(fastest, 5 * n * (n * n - 1) / (lean - middle * sum)));
      const whole = Math.round(measured), unsure = measured ** 2 / (600 * n ** 1.5);
      const tempo = Math.abs(measured - whole) < unsure ? whole : Number(measured.toFixed(1));
      return { first: sum / n - middle * 60 / tempo, taps: next, tempo };
    },
  },
  display(context) {
    const beats = instruments.sample(context, "beats"), [beat, bar, length] = ["beat", "bar", "length"].map(key => context.output(key));
    return [
      instruments.mount(ui.fixed(width, height, measure(beat, bar, length, beats === null ? null : barOf(beats))), {},
        { length: 17, beat: 55, bar: shelf + 9 }),
      pad(beat),
      instruments.encoder(context, "tempo", {
        min: slowest, max: fastest, step: 1, unit: "BPM", output: false, ...context.ports.tempo.connected && { format: "integer" },
      }),
      instruments.number(context, "beats", { min: 1, max: longest, format: "integer" }),
    ];
  },
};
