import { boolean, input, sound, ui } from "@gemma/core";
import { play } from "@gemma/core/internal.ts";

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
  execute({ sound, on }) {
    if (sound && on) play(sound);
    return {};
  },
  display: () => [ui.ports(ui.readout("Speaker"), { input: "sound" }), ui.select("on")],
};
