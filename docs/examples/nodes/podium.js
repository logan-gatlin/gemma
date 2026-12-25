import { array, instruments, output, string, ui, variadic } from "@gemma/core";

const places = ["First", "Second", "Third"];

export default {
  name: "Podium",
  description: "Put names in the order of their ports",
  inputs: { place: variadic(string(), null, "The name for this place.") },
  labels: { inputs: { place: i => places[i] ?? `Place ${i + 1}` } },
  outputs: { names: output(array(string()), "All names, the first one at the front.") },
  execute({ inputs }) {
    return { names: Object.values(inputs).filter(name => name !== null) };
  },
  display({ ports, output }) {
    const rows = Object.entries(ports).map(([input, { value }]) =>
      ui.ports(ui.readout(value), { input }));
    const all = ui.readout(output("names")?.join(", ") || null);
    return [...rows, instruments.addInput("place"), ui.ports(all, { output: "names" })];
  },
};
