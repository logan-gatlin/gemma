import { boolean, input, sound, ui } from "@gemma/core";

export default {
  name: "Loudspeaker",
  description: "Play a sound while it is switched on",
  accent: "#f0a35e",
  speaker: true,
  inputs: {
    sound: input(sound(), null, "The sound to play."),
    on: input(boolean(), true, "Plays while this is on."),
  },
  outputs: {},
  execute({ inputs, play }) {
    if (inputs.sound && inputs.on) play(inputs.sound);
    return {};
  },
  display: () => [ui.ports(ui.readout("Speaker"), { input: "sound" }), ui.select("on")],
};
