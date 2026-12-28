import { array, boolean, input, node, number, output, setting, string, struct, typeOf } from "@gemma/core";
import { cabled, connection, deliver, noteName } from "@gemma/core/internal.ts";
import { canvas, field, piano, plate } from "@gemma/ui";
import { arrivals } from "./arrivals.ts";
import { midi, played } from "./midi.ts";
import { binding, listen, parted, width } from "./learn.ts";

interface Note { pitch: number; velocity: number; pressed: boolean }
interface Voice extends Note { since: number }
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
      arrived: arrivals(struct({ pitch: number(), velocity: number(), pressed: boolean() }), "key press and release"),
    };
  },
  execute({ count, keyboard }, last) {
    if (count === null) return null;
    const [part, device] = parted(keyboard), session = device ? connection(midi(device)) : 0;
    const same = keyboard === last.keyboard && last.session === session, arrived: Note[] = [];
    const listenToVoices = cabled("pitch") || cabled("velocity") || cabled("pressed"), rows: ReturnType<typeof lists>[] = [];
    const held = new Set<number>(same ? last.held : []);
    const voices: Voice[] = Array.from({ length: Math.floor(count) }, (_, i) => same && last.voices?.[i] ? { ...last.voices[i] } : still());
    let time = same ? last.time ?? 0 : 0;
    if (device && voices.length) played(part, device, (_, kind, pitch, velocity) => {
      const all = kind === 11 && (pitch === 120 || pitch === 123);
      if (all) {
        for (const pitch of held) arrived.push({ pitch, velocity: 0, pressed: false });
        held.clear();
        for (const voice of voices) if (voice.pressed) Object.assign(voice, { pressed: false, velocity: 0, since: ++time });
      } else if (kind === 8 || kind === 9) {
        const pressed = kind === 9 && velocity > 0, note = { pitch, velocity: pressed ? velocity / 127 : 0, pressed };
        arrived.push(note);
        if (pressed) held.add(pitch);
        else held.delete(pitch);
        const voice = voices.find(voice => voice.pressed && voice.pitch === pitch) ?? (pressed ? voices.reduce(earlier) : null);
        if (voice) Object.assign(voice, note, { since: ++time });
      } else return;
      if (listenToVoices) rows.push(lists(voices));
    });
    deliver("arrived", rows);
    return { ...lists(voices), arrived, voices, time, held: [...held], session };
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
    return plate(binding(keyboard), keys.ports({ output: "arrived" }), listen("keyboard", wish), field("count"), voices);
  },
});
