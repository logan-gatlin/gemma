import { instruments, number, output, ui, setting, string } from "@gemma/core";
import { arrived } from "@gemma/core/internal.ts";

export default {
  name: "Knob",
  description: "Follow a knob, a key or a stick that is plugged into the computer",
  settings: { control: setting(string(), "") },
  outputs: { value: output(number(), "How far it is turned, from 0 to 1.") },
  connect({ config, watch, emit }) {
    if (!config.control) return;
    watch(config.control, value => {
      if (typeof value === "number") emit({ value });
    });
  },
  inFilm: true,
  execute() {
    return arrived() ?? { value: 0 };
  },
  display({ config, outputs }) {
    return [
      ui.readout(config.control || null),
      instruments.springKeys([[ui.learn("control"), "Learn"]]),
      ui.ports(ui.readout(outputs.value), { output: "value" }),
    ];
  },
};
