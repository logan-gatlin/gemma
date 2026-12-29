import { address, boolean, choice, delta, input, node, number, output, read, setting, sound, typeOf } from "@gemma/core";
import { connection, elapsed, soundKey, soundSpan } from "@gemma/core/internal.ts";
import { canvas, field, plate } from "@gemma/ui";
import { follow, label, ltc, mtc, rates } from "./timecode.ts";

const width = 266, height = 96, dark = "#283b3c";
const bars = ["m2 0h13", "m17 2v13", "m17 19v13", "m2 34h13", "m0 19v13", "m0 2v13", "m2 17h13"];
const digits = [63, 6, 91, 79, 102, 109, 125, 7, 127, 111];
type Reader = ReturnType<typeof ltc> | ReturnType<typeof mtc>;
interface Memory { reader?: Reader | null; wire?: string; session?: number; now?: number; rate?: string; seconds?: number | null }

export default node({
  name: "Timecode In",
  description: "Follow a sound desk or film player by LTC from a sound cable or MTC from a MIDI device",
  tags: ["time code", "LTC", "MTC", "SMPTE", "MIDI", "sync", "chase", "drop frame", "show control", "cue", "timeline", "transport"],
  accent: "#ffb45c",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round">
    <rect x="1.5" y="3" width="15" height="12" rx="2"/><path d="M4.5 6v6m2-6v6m5-6v6m2-6v6M9 7v1m0 2v1"/>
  </svg>`,
  settings: {
    device: setting(address("midi:"), "", "The MIDI input carrying MTC when no sound cable is connected."),
    rate: setting(choice(...rates), "Auto", "The recorded frame rate for variable speed LTC or 29.97 without dropped frames."),
  },
  inputs: { sound: input(sound(), null, "LTC on either channel of Sound Input or a sound file, taking priority over MIDI.") },
  outputs: {
    seconds: output(number({ unit: "s" }), "Time in seconds, running on for half a second after losing lock, then holding."),
    locked: output(boolean(), "On while valid timecode is arriving."),
  },
  execute({ sound, device, rate }, last: Memory): ReturnType<typeof follow> & { reader: Reader | null; wire: string; now: number; session?: number; error: string | null } {
    const audio = !!typeOf("sound");
    if (!audio && !device) return { reader: null, wire: "", now: 0, error: null, ...follow(undefined, 0) };
    const wire = audio ? soundKey("sound") : device;
    const before = wire === last.wire && (!audio || rate === last.rate) ? last.reader : null;
    if (audio) {
      const prior = before && "tracks" in before ? before : undefined;
      const hz = sound?.rate ?? (prior?.rate || 48000), span = soundSpan(hz);
      const now = span.live ? (last.now ?? 0) + delta() : elapsed();
      const reader = ltc(prior, sound, now, rate, span.live ? undefined : span.first / hz);
      return { reader, wire, now, error: null, ...follow(reader.anchor, now, prior && last) };
    }
    const now = (last.now ?? 0) + delta();
    let messages: readonly Uint8Array[] = [], error = null;
    try { messages = read<readonly Uint8Array[]>(device) ?? []; }
    catch (fault) { error = String(fault); }
    const session = connection(device), same = session === last.session && !error;
    const midi = before && "parts" in before ? before : undefined;
    const reader = mtc(midi, messages, now, same);
    return { reader, wire, session, now, error, ...follow(reader.anchor, now, midi && last) };
  },
  display(_, { reader, seconds, locked, coasting }) {
    const audio = !!typeOf("sound"), anchor = (reader as Reader | null)?.anchor;
    const pairs = anchor && seconds != null ? label(seconds, anchor) : null;
    const ink = locked ? "cable" : coasting ? "hand" : "quiet";
    const panel = canvas(width, height, p => {
      p.rect(0, 0, width, height, "glass");
      for (let i = 0; i < 4; i++) {
        const x = 18 + i * 63;
        for (let j = 0; j < 2; j++) {
          const glyph = pairs ? digits[Number(pairs[i][j])] : 64;
          bars.forEach((bar, bit) => p.path(`M${x + j * 24} 15${bar}`, {
            stroke: glyph & (1 << bit) ? ink : dark, width: 3.5,
          }));
        }
        if (i === 3) continue;
        p.circle(x + 52, 24, 2.4, ink);
        p.circle(x + 52, 40, 2.4, ink);
        if (i === 2 && anchor?.drop) p.path(`M${x + 52} 40l-3 6`, { stroke: ink, width: 2.5 });
      }
      const speed = anchor?.speed ?? 0;
      const rate = anchor ? Number(anchor.fps.toFixed(2)) + (anchor.drop ? " DF" : " fps") : "";
      p.show(audio ? "LTC" : "MTC", 14, 61, 36, 24, { color: "bright", size: 13, align: "start" });
      p.show(rate, 51, 61, 80, 24, { color: "quiet", size: 13, align: "start" });
      if (speed && (locked || coasting)) p.path(speed < 0 ? "M159 68l-9 5 9 5Z" : "M150 68l9 5-9 5Z", { fill: ink });
      p.circle(247, 73, 4, { fill: ink, glow: locked ? 2 : 0 });
      if (!locked) p.show(coasting ? "Coasting" : anchor ? "Held" : "Waiting", 164, 61, 72, 24, { color: ink, size: 13, align: "end" });
    }).ports({ input: "sound", output: "seconds", at: 0.3 }).ports({ output: "locked", at: 0.8 });
    return plate(panel, audio ? !anchor?.drop && field("rate", { label: "" }) : field("device", { label: "" }));
  },
});
