import { array, boolean, input, node, number, output, setting, string, typeOf } from "@gemma/core";
import { noteName } from "@gemma/core/internal.ts";
import { canvas, field, piano, plate } from "@gemma/ui";
import { played } from "./midi.ts";
import { binding, listen, parted, width } from "./learn.ts";

interface Voice { pitch: number; velocity: number; pressed: boolean; since: number }
const wish = { part: "Notes" };
const still = (): Voice => ({ pitch: 60, velocity: 0, pressed: false, since: 0 });
const lists = (voices: readonly Voice[]) => ({ pitch: voices.map(voice => voice.pitch), velocity: voices.map(voice => voice.velocity), pressed: voices.map(voice => voice.pressed) });
const earlier = (a: Voice, b: Voice) => (Number(a.pressed) - Number(b.pressed) || a.since - b.since) <= 0 ? a : b;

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
  display({ keyboard }, outputs) {
    const pitch = outputs.pitch ?? [], velocity = outputs.velocity ?? [], pressed = outputs.pressed ?? [];
    const keys = piano(width, pitch.flatMap((note, i) => note !== null && pressed[i] ? [note] : []));
    const rows = ["pitch", "velocity", "pressed"] as const, line = 50, height = rows.length * line;
    const voices = canvas(width, height, p => {
      p.rect(0, 0, width, height, "glass");
      if (!pitch.length) return void p.show(null, 0, 0, width, height);
      const step = (width - 12) / pitch.length;
      pitch.forEach((value, i) => {
        const x = 6 + (i + 0.5) * step, fill = pressed[i] ? "hand" : "faint", w = Math.min(step * 0.64, 16);
        if (step >= 24) p.show(value === null ? null : noteName(value), x - step / 2, 0, step, line, { color: fill, size: 12 });
        else if (value !== null) p.rect(x - w / 2, line - 9 - value * (line - 18) / 127, w, 2, fill);
        const size = Math.max(2, (velocity[i] ?? 0) * 28);
        p.rect(x - w / 2, 2 * line - 9 - size, w, size, { radius: 1, fill });
        p.circle(x, 2.5 * line, Math.min(5, step * 0.35), fill);
      });
    });
    rows.forEach((output, i) => voices.ports({ output, at: (i + 0.5) / rows.length }));
    return plate(binding(keyboard), keys, listen("keyboard", wish), field("count"), voices);
  },
});
