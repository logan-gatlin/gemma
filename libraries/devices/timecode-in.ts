import { all, delta, read, warn, type Sound, type Address, type Seconds } from "@gemma/core";
import { connection, elapsed, soundKey, soundSpan, plugged } from "@gemma/core/internal.ts";
import { canvas, field, plate } from "@gemma/ui";
import { follow, label, ltc, mtc } from "./timecode.ts";

const width = 266, height = 96, dark = "#283b3c";
const bars = ["m2 0h13", "m17 2v13", "m17 19v13", "m2 34h13", "m0 19v13", "m0 2v13", "m2 17h13"];
const digits = [63, 6, 91, 79, 102, 109, 125, 7, 127, 111];
type Reader = ReturnType<typeof ltc> | ReturnType<typeof mtc>;
interface Clock { reader: Reader; wire: string; session?: number; now: number; rate?: string; seconds: number | null; coasting: boolean }

type Row = {
  /** LTC on either channel of Sound Input or a sound file, taking priority over MIDI. */
  sound: Sound | null;
};

type Result = {
  /** Time in seconds, running on for half a second after losing lock, then holding. */
  seconds: Seconds | null;
  /** On while valid timecode is arriving. */
  locked: boolean | null;
};

export default class TimecodeIn {
  static meta = {
    name: "Timecode In",
    description: "Follow a sound desk or film player by LTC from a sound cable or MTC from a MIDI device",
    tags: ["time code", "LTC", "MTC", "SMPTE", "MIDI", "sync", "chase", "drop frame", "show control", "cue", "timeline", "transport"],
    accent: "#ffb45c",
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round">
      <rect x="1.5" y="3" width="15" height="12" rx="2"/><path d="M4.5 6v6m2-6v6m5-6v6m2-6v6M9 7v1m0 2v1"/>
    </svg>`,
  };
  device: Address<"midi:"> = "";

  private clocks: Clock[] = [];
  rate: "Auto" | "24" | "25" | "29.97" | "30" = "Auto";

  execute(given: readonly Row[]): Result[] {
    this.clocks.length = given.length;
    const audio = plugged("sound"), wire = audio ? soundKey("sound") : this.device;
    const { rate } = this;
    return given.map(({ sound }, i) => {
      if (!audio && !wire) {
        delete this.clocks[i];
        return { seconds: null, locked: false };
      }
      const clock = this.clocks[i], before = clock?.wire === wire && (!audio || rate === clock.rate) ? clock : undefined;
      let reader: Reader, now: number, session: number | undefined;
      if (audio) {
        const prior = before && "tracks" in before.reader ? before.reader : undefined;
        const hz = sound?.rate ?? (prior?.rate || 48000), span = soundSpan(hz);
        now = span.live ? (clock?.now ?? 0) + delta() : elapsed();
        reader = ltc(prior, sound, now, rate, span.live ? undefined : span.first / hz);
      } else {
        now = (clock?.now ?? 0) + delta();
        let messages: readonly Uint8Array[] = [];
        try {
          messages = read<readonly Uint8Array[]>(wire) ?? [];
          session = connection(wire);
        } catch (fault) {
          warn(String(fault));
        }
        const midi = before && "parts" in before.reader ? before.reader : undefined;
        reader = mtc(midi, messages, now, session !== undefined && session === before?.session);
      }
      const { seconds, locked, coasting } = follow(reader.anchor, now, before);
      this.clocks[i] = { reader, wire, session, now, rate, seconds, coasting };
      return { seconds, locked };
    });
  }

  display() {
    const view = all<TimecodeIn>(), { seconds, locked } = view.outputs[view.index] ?? {};
    const audio = plugged("sound"), clock = this.clocks[view.index], anchor = clock?.reader.anchor, coasting = clock?.coasting;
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
  }
}
