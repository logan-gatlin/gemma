import { all, type Range, type Step } from "@gemma/core";
import { cabled, connection, noteName } from "@gemma/core/internal.ts";
import { canvas, field, piano, plate } from "@gemma/ui";
import { Changes } from "./arrivals.ts";
import { midi, played } from "./midi.ts";
import { binding, listen, parted, width } from "./learn.ts";

interface Note { pitch: number; velocity: number; pressed: boolean }
interface Voice extends Note { since: number }
const wish = { part: "Notes" };
const still = (): Voice => ({ pitch: 60, velocity: 0, pressed: false, since: 0 });
const lists = (voices: readonly Voice[]) => ({ pitch: voices.map(voice => voice.pitch), velocity: voices.map(voice => voice.velocity), pressed: voices.map(voice => voice.pressed) });
const earlier = (a: Voice, b: Voice) => (Number(a.pressed) - Number(b.pressed) || a.since - b.since) <= 0 ? a : b;

type Row = {
  /** How many notes can sound at the same time. */
  count: Range<1, 64> & Step<1> | null;
};

type Result = {
  /** The pitch of each note, where 60 is middle C. */
  pitch: readonly number[] | null;
  /** How hard each note was struck, from 0 to 1. */
  velocity: readonly number[] | null;
  /** Whether each note is still held. */
  pressed: readonly boolean[] | null;
  /** Every key press and release since the last picture, in order. */
  arrived: readonly Note[] | null;
};

export default class Notes {
  static meta = {
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <rect x="2" y="3.5" width="14" height="11" rx="1.4"/><path d="M6.7 14.5v-4m4.6 4v-4M5.6 3.8v6.4h2.2V3.8m2.4 0v6.4h2.2V3.8"/>
    </svg>`,
    accent: "#ffb45c",
    name: "Notes",
    description: "Follow the notes played on a keyboard",
    tags: ["midi", "piano", "synth", "velocity", "chord", "melody", "pitch", "music", "voice", "polyphony", "learn", "drum", "pad", "input", "keyboard"],
  };
  keyboard = "";
  private listening = "";

  count: Range<1, 64> & Step<1> = 8;
  private players: { session: number; voices: Voice[]; held: Set<number>; time: number }[] = [];

  execute(given: readonly Row[]): Result[] {
    if (this.listening !== this.keyboard) {
      this.players = [];
      this.listening = this.keyboard;
    }
    this.players.length = given.length;
    const [part, device] = parted(this.keyboard), session = device ? connection(midi(device)) : 0;
    const listenToVoices = cabled("pitch") || cabled("velocity") || cabled("pressed");
    const changes = new Changes();
    const rows = given.map(({ count }, i) => {
      if (count === null) {
        delete this.players[i];
        return { pitch: null, velocity: null, pressed: null, arrived: null };
      }
      const arrived: Note[] = [];
      let event = 0;
      if (this.players[i]?.session !== session) this.players[i] = { session, voices: [], held: new Set(), time: 0 };
      const player = this.players[i], { held, voices } = player;
      voices.length = Math.min(voices.length, Math.floor(count));
      while (voices.length < Math.floor(count)) voices.push(still());
      if (device && voices.length) played(part, device, (_, kind, pitch, velocity) => {
        const all = kind === 11 && (pitch === 120 || pitch === 123);
        if (all) {
          for (const pitch of held) arrived.push({ pitch, velocity: 0, pressed: false });
          held.clear();
          for (const voice of voices) if (voice.pressed) Object.assign(voice, { pressed: false, velocity: 0, since: ++player.time });
        } else if (kind === 8 || kind === 9) {
          const pressed = kind === 9 && velocity > 0, note = { pitch, velocity: pressed ? velocity / 127 : 0, pressed };
          arrived.push(note);
          if (pressed) held.add(pitch);
          else held.delete(pitch);
          const voice = voices.find(voice => voice.pressed && voice.pitch === pitch) ?? (pressed ? voices.reduce(earlier) : null);
          if (voice) Object.assign(voice, note, { since: ++player.time });
        } else return;
        if (listenToVoices) changes.add(event++, i, lists(voices));
      });
      return { ...lists(voices), arrived };
    });
    return changes.send(rows, "pitch", "velocity", "pressed");
  }

  display() {
    const { keyboard } = this;
    const view = all<Notes>(), outputs = view.outputs[view.index] ?? {};
    const pitch = outputs.pitch ?? [], velocity = outputs.velocity ?? [], pressed = outputs.pressed ?? [];
    const keys = piano(width, pitch.flatMap((note, i) => pressed[i] ? [note] : []));
    const rows = ["pitch", "velocity", "pressed"] as const, line = 50, height = rows.length * line;
    const voices = canvas(width, height, p => {
      p.rect(0, 0, width, height, "glass");
      if (!pitch.length) return void p.show(null, 0, 0, width, height);
      const step = (width - 12) / pitch.length;
      pitch.forEach((value, i) => {
        const x = 6 + (i + 0.5) * step, fill = pressed[i] ? "hand" : "faint", w = Math.min(step * 0.64, 16);
        if (step >= 24) p.show(noteName(value), x - step / 2, 0, step, line, { color: fill, size: 12 });
        else p.rect(x - w / 2, line - 9 - value * (line - 18) / 127, w, 2, fill);
        const size = Math.max(2, velocity[i] * 28);
        p.rect(x - w / 2, 2 * line - 9 - size, w, size, { radius: 1, fill });
        p.circle(x, 2.5 * line, Math.min(5, step * 0.35), fill);
      });
    });
    rows.forEach((output, i) => voices.ports({ output, at: (i + 0.5) / rows.length }));
    return plate(binding(keyboard), keys.ports({ output: "arrived" }), listen("keyboard", wish), field("count"), voices);
  }
}
