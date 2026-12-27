import { array, boolean, input, instruments, node, number, output, ui, type Tools, setting, string, typeOf } from "@gemma/core";
import { played } from "./midi.ts";
import { learn, parted, plate, width } from "./learn.ts";

interface Voice { pitch: number; velocity: number; pressed: boolean; since: number }
const { amber, dim } = instruments;
const wish = { part: "Notes" };
const still = (): Voice => ({ pitch: 60, velocity: 0, pressed: false, since: 0 });
const lists = (voices: readonly Voice[]) => ({ pitch: voices.map(voice => voice.pitch), velocity: voices.map(voice => voice.velocity), pressed: voices.map(voice => voice.pressed) });
const earlier = (a: Voice, b: Voice) => (Number(a.pressed) - Number(b.pressed) || a.since - b.since) <= 0 ? a : b;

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
  settings: { keyboard: setting(string(), "") },
  inputs: { count: input(number({ min: 1, max: 64, step: 1 }), 8, "How many notes can sound at the same time.") },
  outputs: ({ count: most }) => {
    const count = typeOf("count") ? undefined : Math.floor(most);
    return {
      pitch: output(array(number(), count), "The pitch of each note, where 60 is middle C."),
      velocity: output(array(number(), count), "How hard each note was struck, from 0 to 1."),
      pressed: output(array(boolean(), count), "Whether each note is still held."),
    };
  },
  execute({ count, keyboard }, last) {
    if (count === null) return null;
    const same = keyboard === last.keyboard;
    const voices: Voice[] = Array.from({ length: Math.floor(count) }, (_, i) => same && last.voices?.[i] ? { ...last.voices[i] } : still());
    let time = last.time ?? 0;
    const [part, device] = parted(keyboard);
    if (device && voices.length) played(part, device, (_, kind, pitch, velocity) => {
      const all = kind === 11 && (pitch === 120 || pitch === 123);
      if (kind === 8 || kind === 9 && !velocity || all) {
        for (const voice of voices) if (voice.pressed && (all || voice.pitch === pitch)) Object.assign(voice, { pressed: false, velocity: 0, since: ++time });
      } else if (kind === 9) {
        const voice = voices.find(voice => voice.pressed && voice.pitch === pitch) ?? voices.reduce(earlier);
        Object.assign(voice, { pitch, pressed: true, velocity: velocity / 127, since: ++time });
      }
    });
    return { ...lists(voices), voices, time };
  },
  display({ config, outputs }) {
    const pitch = outputs.pitch ?? [], velocity = outputs.velocity ?? [], pressed = outputs.pressed ?? [];
    const tone = (i: number) => pressed[i] ? amber : dim;
    return [
      plate(parted(config.keyboard), { asked: ["Play a note", "on the keyboard to follow"] }),
      instruments.piano(width, new Set(pitch.filter((_, i) => pressed[i]))),
      learn("keyboard", { wish }),
      ui.number("count"),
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
