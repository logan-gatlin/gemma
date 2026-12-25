import { array, instruments, output, string, ui, variadic } from "@gemma/core";

const places = ["First", "Second", "Third"];

export default {
  name: "Podium",
  description: "Put names in the order of their ports",
  inputs: { place: variadic(string(), null, "The name for this place.") },
  labels: { inputs: { place: i => places[i] ?? `Place ${i + 1}` } },
  outputs: { names: output(array(string()), "All names, the first one at the front.") },
  execute({ inputs }) {
    return { names: inputs.place.filter(name => name !== null) };
  },
  display({ ports, outputs }) {
    const rows = ports.place.map(({ name, value }) =>
      ui.ports(ui.readout(value), { input: name }));
    const all = ui.readout(outputs.names?.join(", ") || null);
    return [...rows, instruments.addInput("place"), ui.ports(all, { output: "names" })];
  },
};
