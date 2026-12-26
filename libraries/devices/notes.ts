import { array, boolean, clamp, input, instruments, node, number, output, ui, type Tools } from "@gemma/core";
import { learn, parted, plate, width } from "./learn.ts";

interface Voice { pitch: number; velocity: number; pressed: boolean; since: number }
type Lists = ReturnType<typeof lists>;
type Struck = readonly [pitch: number, velocity: number];
const { amber, dim } = instruments;
const bounds = { min: 1, max: 64 }, wish = { part: "Notes" };
const countOf = (n: number) => clamp(Math.floor(n), bounds.min, bounds.max);
const still = (): Voice => ({ pitch: 60, velocity: 0, pressed: false, since: 0 });
const lists = (voices: readonly Voice[]) => ({ pitch: voices.map(voice => voice.pitch), velocity: voices.map(voice => voice.velocity), pressed: voices.map(voice => voice.pressed) });
const earlier = (a: Voice, b: Voice) => (Number(a.pressed) - Number(b.pressed) || a.since - b.since) <= 0 ? a : b;

function player(emit: (values: Lists) => void) {
  let voices: Voice[] = [], held: readonly Struck[] = [], time = 0;
  const show = () => emit(lists(voices));
  const sounds = (list: readonly Struck[], pitch: number) => list.some(([other]) => other === pitch);
  function play(notes: readonly Struck[]) {
    for (const voice of voices)
      if (voice.pressed && !sounds(notes, voice.pitch)) Object.assign(voice, { velocity: 0, pressed: false, since: ++time });
    const fresh = notes.filter(([pitch]) => !sounds(held, pitch));
    held = notes;
    for (const [pitch, velocity] of voices.length ? fresh : []) {
      const voice = voices.reduce(earlier);
      if (voice.pressed) {
        Object.assign(voice, { velocity: 0, pressed: false });
        show();
      }
      Object.assign(voice, { pitch, velocity, pressed: true, since: ++time });
    }
    show();
  }
  function resize(count: number) {
    const first = !voices.length, notes = held;
    voices = Array.from({ length: count }, (_, i) => voices[i] ?? still());
    if (first) held = [];
    play(notes);
  }
  return { play, resize };
}

const strip = <T>(output: string, values: readonly T[], paint: (p: Tools, value: T, x: number, wide: number, i: number) => void) => ui.ports(instruments.screen(26, p => {
  const wide = (width - 8) / values.length;
  values.forEach((value, i) => paint(p, value, 4 + (i + 0.5) * wide, wide, i));
}, width), { output });

export default node({
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <rect x="2" y="3.5" width="14" height="11" rx="1.4"/><path d="M6.7 14.5v-4m4.6 4v-4M5.6 3.8v6.4h2.2V3.8m2.4 0v6.4h2.2V3.8"/>
  </svg>`,
  accent: "#ffb45c",
  name: "Notes", description: "Follow the notes played on a keyboard",
  tags: ["midi", "piano", "synth", "velocity", "chord", "melody", "pitch", "music", "voice", "polyphony", "learn", "drum", "pad", "input", "keyboard"],
  config: { keyboard: "" },
  inputs: { count: input(number(), 8, "How many notes can sound at the same time.") },
  outputs: ({ config, connected }) => {
    const count = connected.includes("count") ? "*" : countOf(config.count);
    return {
      pitch: output(array(number(), count), "The pitch of each note, where 60 is middle C."),
      velocity: output(array(number(), count), "How hard each note was struck, from 0 to 1."),
      pressed: output(array(boolean(), count), "Whether each note is still held."),
    };
  },
  connect({ config, watch, emit }) {
    const { play, resize } = player(emit);
    if (config.keyboard) watch(config.keyboard, play);
    return ({ inputs: { count } }) => {
      if (count !== null) resize(countOf(count));
    };
  },
  inFilm: ({ config }) => !config.keyboard,
  execute({ inputs: { count }, arrived }) {
    if (count === null) return null;
    return arrived ?? lists(Array.from({ length: countOf(count) }, still));
  },
  display({ config, outputs }) {
    const pitch = outputs.pitch ?? [], velocity = outputs.velocity ?? [], pressed = outputs.pressed ?? [];
    const tone = (i: number) => pressed[i] ? amber : dim;
    return [
      plate(parted(config.keyboard), { asked: ["Play a note", "on the keyboard to follow"] }),
      instruments.piano(width, new Set(pitch.filter((_, i) => pressed[i]))),
      learn("keyboard", { wish }),
      ui.number("count", { format: "integer", ...bounds }),
      strip("pitch", pitch, (p, value, x, wide, i) => {
        if (wide >= 24) p.text(instruments.noteName(value), x, 17.5, tone(i), 11, "middle", wide - 2);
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
});
