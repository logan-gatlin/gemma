import { boolean, input, instruments, node, number, ui, type Port, setting, string, write } from "@gemma/core";
import { midi, small } from "./midi.ts";
import { channelField, channelInput, chosen, onChannel, width } from "./learn.ts";

const notes = (channel: number | null) => onChannel("Notes", channel);

export default node({
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M6.5 14V4.2l8-1.7v9.8"/><circle cx="4.4" cy="14" r="2.1"/><circle cx="12.4" cy="12.3" r="2.1"/>
  </svg>`,
  accent: "#ffb45c",
  name: "Notes Out", description: "Play notes on a synthesizer or another program",
  tags: ["instrument", "midi", "piano", "synth", "keyboard", "pitch", "velocity", "chord", "output", "music", "drum", "send"],
  settings: { device: setting(string(), "") },
  inputs: {
    pitch: input(number({ min: 0, max: 127, step: 1 }), 60, "The pitch of the note, where 60 is middle C."),
    velocity: input(number({ min: 0, max: 1, span: [0, 1], unit: "%" }), 0.8, "How hard the note is struck, from 0 to 1."),
    pressed: input(boolean(), false, "Plays the note while this is on."),
    channel: channelInput,
  },
  outputs: {},
  execute({ pitch, velocity, pressed, channel, device }, last) {
    const wire = device ? midi(device) : null;
    if (last.wire && last.wire !== wire) write(last.wire, null);
    if (wire) write(wire, pressed && pitch !== null && velocity && channel !== null
      ? Uint8Array.of(144 + (Math.floor(channel) - 1), Math.round(pitch), Math.max(1, small(velocity))) : null);
    return { wire };
  },
  display({ config, ports: { pitch, pressed, channel } }) {
    const at = <T>(port: Port<T>, i: number) => port.all?.[i] ?? port.value, count = Math.max(1, pitch.all?.length ?? 0, pressed.all?.length ?? 0);
    const down = Array.from({ length: count }, (_, i) => at(pressed, i) ? at(pitch, i) : null).filter(n => n !== null).map(Math.round);
    return [
      instruments.piano(width, new Set(down)),
      ui.number("pitch"),
      ui.number("velocity"),
      ui.ports(instruments.springKeys([[ui.hold("pressed"), "Play", pressed.connected]], { width }), { input: "pressed" }),
      channelField(),
      chosen(config.device, "midi", notes(channel.value)),
    ];
  },
});
