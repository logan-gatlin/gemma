import { boolean, input, node, number, output, setting, sound } from "@gemma/core";
import { plate } from "@gemma/ui";
import { deck, speed } from "./deck.ts";
import { beatsOf, listen, sureness, type Pulse } from "./pulse.ts";
import { incoming, type Source } from "./samples.ts";

interface Memory { readonly pulse?: Pulse | null; readonly source?: Source | null; readonly fell?: number }

export default node({
  name: "Find Tempo", accent: "#f0a35e",
  description: "Hear how fast music goes and when each beat falls",
  tags: ["bpm", "beat", "tempo", "beat detection", "music", "rhythm", "sync", "kick", "dance", "dj", "audio reactive", "metronome", "tap", "follow", "pulse", "analyze"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <circle cx="7.6" cy="9.8" r="6"/><circle cx="7.6" cy="9.8" r="1.2" fill="currentColor" stroke="none"/><path d="M15.8 2.2v6.6l-4 3.4"/>
  </svg>`,
  settings: { shift: setting(number(), 0), told: setting(number(), null) },
  inputs: { sound: input(sound(), null, "The music to listen to.") },
  outputs: {
    beat: output(boolean(), "On for a moment on every beat."),
    tempo: output(number({ unit: "BPM" }), "How many beats there are in a minute, or nothing while no beat is found."),
  },
  execute({ sound, shift, told }, { pulse: before, source, fell, tempo: shown }: Memory & { readonly tempo?: number | null }) {
    const heard = sound || before?.tempo ? incoming(sound, source) : null;
    if (!heard) return { beat: null, tempo: null, pulse: null, source: null, turned: null, sure: 0 };
    const pulse = listen(before, heard.sound, told), beats = beatsOf(pulse), memory = { pulse, source: heard.source, sure: sureness(pulse) };
    if (beats === null) return { ...memory, beat: null, tempo: null, turned: null };
    const turned = beats + (shift ?? 0), last = shown == null || fell === undefined || turned >= fell + 1 || turned < fell - 0.5 ? Math.floor(turned) : fell;
    return {
      ...memory, turned, fell: last, beat: Math.abs(turned - last) * 60 / pulse.pace < 0.1,
      tempo: shown && Math.abs(shown - pulse.pace) < 0.06 ? shown : Math.round(10 * pulse.pace) / 10,
    };
  },
  display: ({ sound, shift }, { tempo = null, turned = null, sure = 0 }) => plate(deck(sound !== null, shift ?? 0, turned, sure), speed(tempo)),
});
