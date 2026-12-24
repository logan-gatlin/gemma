import { array, boolean, input, instruments, number, ui } from "@gemma/core";
import { learn, parted, plate, width } from "./learn.js";

const { amber, dim, mint } = instruments;
const bounds = { min: 1, max: 64 }, wish = { part: "Notes" };
const names = ["C", "C♯", "D", "D♯", "E", "F", "F♯", "G", "G♯", "A", "A♯", "B"];
const nameOf = pitch => names[pitch % 12] + (Math.floor(pitch / 12) - 1);
const countOf = voices => Math.max(bounds.min, Math.min(bounds.max, Math.floor(voices)));
const still = () => ({ pitch: 60, velocity: 0, pressed: false, since: 0 });
const lists = voices => Object.fromEntries(["pitch", "velocity", "pressed"].map(key => [key, voices.map(voice => voice[key])]));
const earlier = (a, b) => (a.pressed - b.pressed || a.since - b.since) <= 0 ? a : b;

function player(emit) {
  let voices = [], held = [], time = 0;
  const show = () => emit(lists(voices));
  const sounds = (list, pitch) => list.some(([other]) => other === pitch);
  function play(notes) {
    for (const voice of voices)
      if (voice.pressed && !sounds(notes, voice.pitch)) Object.assign(voice, { pressed: false, since: ++time });
    const fresh = notes.filter(([pitch]) => !sounds(held, pitch));
    held = notes;
    for (const [pitch, velocity] of voices.length ? fresh : []) {
      const voice = voices.reduce(earlier);
      if (voice.pressed) {
        voice.pressed = false;
        show();
      }
      Object.assign(voice, { pitch, velocity, pressed: true, since: ++time });
    }
    show();
  }
  function resize(count) {
    const first = !voices.length, notes = held;
    voices = Array.from({ length: count }, (_, i) => voices[i] ?? still());
    if (first) held = [];
    play(notes);
  }
  return { play, resize };
}

const keys = Array.from({ length: 88 }, (_, i) => {
  const pitch = 21 + i, octave = Math.floor(pitch / 12), step = pitch % 12;
  const black = names[step].length > 1;
  return { pitch, black, at: octave * 7 + [0, 1, 1, 2, 2, 3, 4, 4, 5, 5, 6, 6][step] - 12 };
});
const key = 4, tall = 42;

const piano = pressed => instruments.face(width, tall, ({ draw }) => {
  draw.rect(0, 0, width, tall, { radius: 4, fill: "#14191b" });
  for (const dark of [false, true])
    for (const { pitch, black, at } of keys) {
      if (black !== dark) continue;
      const on = pressed.has(pitch);
      if (black) draw.rect(2 + at * key - 1.4, 3, 2.8, 23, { radius: 0.6, fill: on ? amber : "#1b2123" });
      else draw.rect(2 + at * key + 0.2, 3, key - 0.4, tall - 6, { radius: 0.8, fill: on ? amber : "#f2efe2" });
    }
});

const strip = (output, values, paint) => ui.ports(ui.fixed(width, 26, instruments.face(width, 26, p => {
  const wide = (width - 8) / values.length;
  p.well(0, 0, width, 26);
  values.forEach((value, i) => paint(p, value, 4 + (i + 0.5) * wide, wide, i));
})), { output });

export default {
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <rect x="2" y="3.5" width="14" height="11" rx="1.4"/><path d="M6.7 14.5v-4m4.6 4v-4M5.6 3.8v6.4h2.2V3.8m2.4 0v6.4h2.2V3.8"/>
  </svg>`,
  accent: "#ffb45c",
  name: "Notes", description: "Follow the notes played on a keyboard",
  tags: ["midi", "piano", "synth", "pitch", "velocity", "chord", "voice", "polyphony", "music", "drum", "pad", "learn", "input"],
  config: { keyboard: "" },
  validate: { keyboard: value => typeof value === "string" },
  inputs: { voices: input(number(), 8) },
  outputs: ({ config, connected }) => {
    const count = connected.includes("voices") ? "*" : countOf(config.voices);
    return { pitch: array(number(), count), velocity: array(number(), count), pressed: array(boolean(), count) };
  },
  connect({ config, watch, emit }) {
    const { play, resize } = player(emit);
    if (config.keyboard) watch(config.keyboard, play);
    return ({ inputs: { voices } }) => resize(countOf(voices));
  },
  execute({ inputs: { voices }, arrived }) {
    if (voices === null) return null;
    return arrived ?? lists(Array.from({ length: countOf(voices) }, still));
  },
  display({ config, output }) {
    const pitch = output("pitch") ?? [], velocity = output("velocity") ?? [], pressed = output("pressed") ?? [];
    const tone = i => pressed[i] ? amber : velocity[i] ? mint : dim;
    return [
      plate(parted(config.keyboard), { asked: ["Play a note", "on the keyboard to follow"] }),
      ui.fixed(width, tall, piano(new Set(pitch.filter((_, i) => pressed[i])))),
      learn("keyboard", { wish }),
      ui.number("voices", { format: "integer", ...bounds }),
      strip("pitch", pitch, (p, value, x, wide, i) => {
        if (wide >= 24) p.text(x, 17.5, nameOf(value), tone(i), 11, "middle", wide - 2);
        else p.draw.rect(x - wide * 0.35, 20 - (value / 127) * 14, wide * 0.7, 2, { fill: tone(i) });
      }),
      strip("velocity", velocity, ({ draw }, value, x, wide, i) => {
        const size = Math.max(1, 18 * value);
        draw.rect(x - wide * 0.3, 22 - size, wide * 0.6, size, { radius: Math.min(1.5, size / 2), fill: tone(i) });
      }),
      strip("pressed", pressed, ({ draw }, value, x, wide) => {
        draw.circle(x, 13, Math.min(5, wide * 0.35), { fill: value ? amber : "#2b3d41" });
      }),
    ];
  },
};
