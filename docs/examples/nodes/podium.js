import { array, instruments, output, string, ui, input, optional } from "@gemma/core";

const places = ["First", "Second", "Third"];

export default {
  name: "Podium",
  description: "Put names in the order of their ports",
  inputs: {
    place: i => input(i < 1 ? string() : optional(string()), null, "The name for this place.", {
      label: places[i] ?? `Place ${i + 1}`,
    }),
  },
  outputs: { names: output(array(string()), "All names, the first one at the front.") },
  execute({ place }) {
    return { names: Object.values(place).filter(name => name != null) };
  },
  display({ ports, outputs }) {
    const rows = ports.place.map(({ name, value }) =>
      ui.ports(ui.readout(value), { input: name }));
    const all = ui.readout(outputs.names?.join(", ") || null);
    return [...rows, instruments.addInput("place"), ui.ports(all, { output: "names" })];
  },
};
