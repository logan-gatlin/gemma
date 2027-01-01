import type { Address, Range, Step, Span, Percent } from "@gemma/core";
import { keyAt, soon, plugged } from "@gemma/core/internal.ts";
import { canvas, field, piano, plate } from "@gemma/ui";
import { send, small } from "./midi.ts";
import { destination, onChannel, tall, width } from "./learn.ts";

type Pitch = Range<0, 127> & Step<1>;
const pitches = (pitch: Pitch | readonly Pitch[]) => {
  const list = typeof pitch === "number" ? [pitch] : pitch;
  return [...new Set(list.map(note => Math.max(0, Math.min(127, Math.round(note)))))];
};

type Row = {
  /** The pitch of the note, where 60 is middle C. */
  pitch: Pitch | readonly Pitch[];
  /** How hard the note is struck, from 0 to 1. */
  velocity: Percent & Span<0, 1>;
  /** Plays the note while this is on. */
  pressed: boolean;
  /** The MIDI channel, from 1 to 16. */
  channel: Range<1, 16> & Step<1>;
};

export default class MidiNotesOut {
  static meta = {
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path d="M6.5 14V4.2l8-1.7v9.8"/><circle cx="4.4" cy="14" r="2.1"/><circle cx="12.4" cy="12.3" r="2.1"/>
    </svg>`,
    accent: "#ffb45c",
    name: "MIDI Notes Out",
    description: "Play notes on a synthesizer or another program",
    tags: ["instrument", "notes out", "midi", "piano", "synth", "keyboard", "pitch", "velocity", "chord", "output", "music", "drum", "send"],
  };
  device: Address<"midi:", "save"> = "";
  wire = "";

  channel: Range<1, 16> & Step<1> = 1;
  pitch: Pitch = 60;
  velocity: Percent & Span<0, 1> = 0.8;
  pressed = false;
  held = false;
  pending = false;

  execute({ pitch, velocity, pressed, channel }: Row) {
    const play = this.held || this.pending;
    this.pending = false;
    if (play && !this.held) soon();
    const down = (pressed || play) && velocity ? pitches(pitch) : [];
    send(this, ...down.map(note => Uint8Array.of(143 + Math.floor(channel), note, Math.max(1, small(velocity)))));
  }

  display({ pressed, channel, pitch }: Partial<Row>) {
    const { device } = this, down = (pressed || this.held) && pitch !== undefined ? pitches(pitch) : [];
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
    return plate(keys, field("pitch"), field("velocity"), play.ports({ input: "pressed" }), field("channel"), destination(device, onChannel("Notes", channel)));
  }
}
