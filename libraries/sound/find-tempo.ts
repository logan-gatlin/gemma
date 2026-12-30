import { all, type Sound, type Unit } from "@gemma/core";
import { plate } from "@gemma/ui";
import { deck, speed } from "./deck.ts";
import { beatsOf, listen, sureness, type Pulse } from "./pulse.ts";
import { incoming, type Source } from "./samples.ts";

interface Memory { pulse: Pulse; source: Source; fell?: number; tempo?: number; turned?: number }

type Row = {
  /** The music to listen to. */
  sound: Sound | null;
};

type Result = {
  /** On for a moment on every beat. */
  beat: boolean | null;
  /** How many beats there are in a minute, or nothing while no beat is found. */
  tempo: Unit<"BPM"> | null;
};

export default class FindTempo {
  static meta = {
    name: "Find Tempo", accent: "#f0a35e",
    description: "Hear how fast music goes and when each beat falls",
    tags: ["bpm", "beat", "tempo", "beat detection", "music", "rhythm", "sync", "dance", "dj", "audio reactive", "metronome", "tap", "follow", "pulse", "analyze"],
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <circle cx="7.6" cy="9.8" r="6"/><circle cx="7.6" cy="9.8" r="1.2" fill="currentColor" stroke="none"/><path d="M15.8 2.2v6.6l-4 3.4"/>
    </svg>`,
  };
  shift = 0;
  told: number | null = null;
  private beats: (Memory | undefined)[] = [];

  execute(given: readonly Row[]): Result[] {
    const { shift, told } = this;
    this.beats.length = given.length;
    return given.map(({ sound }, i) => {
      const previous = this.beats[i];
      const heard = sound || previous?.tempo ? incoming(sound, previous?.source) : null;
      if (!heard) {
        this.beats[i] = undefined;
        return { beat: null, tempo: null };
      }
      const pulse = listen(previous?.pulse, heard.sound, told), beats = beatsOf(pulse);
      this.beats[i] = { pulse, source: heard.source };
      if (beats === null) return { beat: null, tempo: null };
      const { tempo: shown, fell } = previous ?? {}, turned = beats + shift;
      const last = shown == null || fell === undefined || turned >= fell + 1 || turned < fell - 0.5 ? Math.floor(turned) : fell;
      const tempo = shown && Math.abs(shown - pulse.pace) < 0.06 ? shown : Math.round(10 * pulse.pace) / 10;
      this.beats[i] = { pulse, source: heard.source, turned, fell: last, tempo };
      return { beat: Math.abs(turned - last) * 60 / pulse.pace < 0.1, tempo };
    });
  }

  display({ sound }: Row) {
    const beat = this.beats[all<FindTempo>().index];
    return plate(deck(sound !== null, this.shift, beat?.turned ?? null, beat ? sureness(beat.pulse) : 0), speed(beat?.tempo ?? null));
  }
}
