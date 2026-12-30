import { all, type Address, type Range, type Step, type Span, type Percent } from "@gemma/core";
import { keyAt, soon, plugged } from "@gemma/core/internal.ts";
import { canvas, field, piano, plate } from "@gemma/ui";
import { send, small } from "./midi.ts";
import { destination, onChannel, tall, width } from "./learn.ts";

const notes = (channel: number | null) => onChannel("Notes", channel);

type Row = {
  /** The pitch of the note, where 60 is middle C. */
  pitch: Range<0, 127> & Step<1> | null;
  /** How hard the note is struck, from 0 to 1. */
  velocity: Percent & Span<0, 1> | null;
  /** Plays the note while this is on. */
  pressed: boolean | null;
  /** The MIDI channel, from 1 to 16. */
  channel: Range<1, 16> & Step<1> | null;
};

export default class NotesOut {
  static meta = {
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path d="M6.5 14V4.2l8-1.7v9.8"/><circle cx="4.4" cy="14" r="2.1"/><circle cx="12.4" cy="12.3" r="2.1"/>
    </svg>`,
    accent: "#ffb45c",
    name: "Notes Out",
    description: "Play notes on a synthesizer or another program",
    tags: ["instrument", "midi", "piano", "synth", "keyboard", "pitch", "velocity", "chord", "output", "music", "drum", "send"],
  };
  device: Address<"midi:", "save"> = "";
  wire = "";

  channel: Range<1, 16> & Step<1> = 1;
  pitch: Range<0, 127> & Step<1> = 60;
  velocity: Percent & Span<0, 1> = 0.8;
  pressed = false;
  held = false;
  pending = false;

  execute(given: readonly Row[]) {
    const play = this.held || this.pending;
    this.pending = false;
    if (play && !this.held) soon();
    return send(this, given, ({ pitch, velocity, pressed, channel }) =>
      (pressed || play) && pitch !== null && velocity && channel !== null
        ? Uint8Array.of(144 + (Math.floor(channel) - 1), Math.round(pitch), Math.max(1, small(velocity))) : null);
  }

  display({ pressed, channel }: Row) {
    const { device } = this, down = new Set<number>();
    for (const { pitch, pressed } of all<NotesOut>().inputs) if ((pressed || this.held) && pitch !== null) down.add(Math.round(pitch));
    const keys = piano(width, down), wired = plugged("pressed");
    const press = ({ held }: { held: boolean }) => {
      if (held && !this.held) this.pending = true;
      this.held = held;
    };
    if (!wired && !plugged("pitch")) keys.cursor("pointer").onDrag(pull => {
      press(pull);
      return { pitch: keyAt(pull.from.x + pull.dx, pull.from.y + pull.dy, width) };
    });
    const play = canvas(width, tall, p => p.show("Play", 0, 0, width, tall, {
      fill: pressed || this.held ? "down" : "key", ...wired ? { onPress: false } : { cursor: "pointer", onDrag: press },
    }));
    return plate(keys, field("pitch"), field("velocity"), play.ports({ input: "pressed" }), field("channel"), destination(device, notes(channel)));
  }
}
