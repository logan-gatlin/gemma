import { address, all, boolean, input, node, number, setting, typeOf, write } from "@gemma/core";
import { keyAt } from "@gemma/core/internal.ts";
import { canvas, field, piano, plate } from "@gemma/ui";
import { small } from "./midi.ts";
import { channelInput, destination, onChannel, tall, width } from "./learn.ts";

const notes = (channel: number | null) => onChannel("Notes", channel);

export default node({
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M6.5 14V4.2l8-1.7v9.8"/><circle cx="4.4" cy="14" r="2.1"/><circle cx="12.4" cy="12.3" r="2.1"/>
  </svg>`,
  accent: "#ffb45c",
  name: "Notes Out", description: "Play notes on a synthesizer or another program",
  tags: ["instrument", "midi", "piano", "synth", "keyboard", "pitch", "velocity", "chord", "output", "music", "drum", "send"],
  settings: { device: setting(address("midi:", { save: true }), "") },
  inputs: {
    pitch: input(number({ min: 0, max: 127, step: 1 }), 60, "The pitch of the note, where 60 is middle C."),
    velocity: input(number({ min: 0, max: 1, span: [0, 1], unit: "%" }), 0.8, "How hard the note is struck, from 0 to 1."),
    pressed: input(boolean(), false, "Plays the note while this is on."),
    channel: channelInput,
  },
  outputs: {},
  execute({ pitch, velocity, pressed, channel, device }, last) {
    const wire = device || null;
    if (last.wire && last.wire !== wire) write(last.wire, null);
    if (wire) write(wire, pressed && pitch !== null && velocity && channel !== null
      ? Uint8Array.of(144 + (Math.floor(channel) - 1), Math.round(pitch), Math.max(1, small(velocity))) : null);
    return { wire };
  },
  display({ device, pitch, pressed, channel }) {
    const [inputs] = all(), pitches = Array.isArray(inputs.pitch) ? inputs.pitch : [pitch], gates = Array.isArray(inputs.pressed) ? inputs.pressed : [pressed];
    const down = new Set<number>();
    for (let i = 0; i < Math.max(pitches.length, gates.length); i++) {
      const key = pitches[i] ?? pitch;
      if ((gates[i] ?? pressed) && key !== null) down.add(Math.round(key));
    }
    const keys = piano(width, down), wired = typeOf("pressed");
    if (!wired && !typeOf("pitch")) keys.cursor("pointer").onDrag({
      pitch: ({ from, dx, dy }) => keyAt(from.x + dx, from.y + dy, width), pressed: ({ held }) => held,
    });
    const play = canvas(width, tall, p => p.show("Play", 0, 0, width, tall, {
      fill: pressed ? "down" : "key", ...wired ? { onPress: false } : { cursor: "pointer", onDrag: { pressed: ({ held }) => held } },
    }));
    return plate(keys, field("pitch"), field("velocity"), play.ports({ input: "pressed" }), field("channel"), destination(device, notes(channel)));
  },
});
