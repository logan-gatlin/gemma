import type { Address, Percent, Range, Step } from "@gemma/core";
import { clamp, controlDrag } from "@gemma/core/internal.ts";
import { canvas, field, knob, moved, plate, row } from "@gemma/ui";
import { send, small } from "./midi.ts";
import { destination, onChannel } from "./learn.ts";

const short = ["Knob", "Bend", "Pressure"];
function part(kind: string, knob: number | null | undefined, channel: number | null) {
  if (kind !== "Knob") return onChannel(kind, channel);
  return knob == null ? null : onChannel(`Knob ${Math.floor(knob)}`, channel);
}

type Row = {
  /** How far to turn it, from 0 to 1, or from -1 to 1 for pitch bend. */
  value: Percent<-1, 1> | null;
  /** Which knob to turn, by its MIDI number. */
  number: Range<0, 127> & Step<1> | null;
  /** The MIDI channel, from 1 to 16. */
  channel: Range<1, 16> & Step<1> | null;
};

export default class ControlOut {
  static meta = {
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path d="M3.6 13.8a6 6 0 1 1 8.2-.6M7.6 9.2 10 5.4M12 10.5h4.5m-2-2 2 2-2 2"/>
    </svg>`,
    accent: "#ffb45c",
    name: "Control Out",
    description: "Turn a knob of a synthesizer or another program",
    tags: ["cc", "midi", "pitch bend", "controller", "fader", "aftertouch", "synth", "send", "automation", "output"],
  };
  device: Address<"midi:", "save"> = "";
  wire = "";
  kind: "Knob" | "Pitch bend" | "Key pressure" = "Knob";
  channel: Range<1, 16> & Step<1> = 1;
  value: Percent<-1, 1> = 0;
  number: Range<0, 127> & Step<1> = 1;

  execute(given: readonly Row[]) {
    const { kind } = this;
    return send(this, given, ({ value, number: knob, channel }) => {
      let message = null;
      if (channel !== null && value !== null) {
        const at = Math.floor(channel) - 1;
        if (kind === "Pitch bend") {
          const bend = 8192 + Math.round(value * (value > 0 ? 8191 : 8192));
          message = Uint8Array.of(224 + at, bend & 127, bend >> 7);
        } else if (kind === "Key pressure") message = Uint8Array.of(208 + at, small(value));
        else if (knob != null) message = Uint8Array.of(176 + at, Math.floor(knob), small(value));
      }
      return message;
    });
  }

  display({ value, number: id, channel }: Row) {
    const { device, kind } = this;
    const bend = kind === "Pitch bend", min = bend ? -1 : 0;
    const dial = bend ? knob("value") : canvas(82, 82, p => p.show(value === null ? null : clamp(value), 0, 0, 82, 82, {
      fill: "knob", min, max: 1, cursor: "ns-resize",
      onDrag: controlDrag("value", ({ dy }) => ({ value: moved(value ?? 0, -dy, 0.01, { min, max: 1 }) })),
    }));
    const face = plate(
      row(dial, field("value", { min }).width(123).height(43).fontSize(22)),
      field("kind", { label: "", names: short }),
      kind === "Knob" && field("number"),
      field("channel"), destination(device, part(kind, id, channel)),
    );
    return kind === "Knob" ? face : face.hide("number");
  }
}
