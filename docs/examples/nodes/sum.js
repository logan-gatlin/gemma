import { instruments, number, output, ui, variadic } from "@gemma/core";

export default {
  name: "Sum",
  description: "Add as many numbers as you like",
  inputs: { term: variadic(number(), null, "A number to add.") },
  outputs: { sum: output(number(), "All numbers together.") },
  execute({ inputs: { term } }) {
    if (!term.length || term.includes(null)) return null;
    return { sum: term.reduce((sum, one) => sum + one) };
  },
  display({ ports, outputs }) {
    const rows = ports.term.map(({ name, value }) =>
      ui.ports(ui.readout(value), { input: name }));
    const sum = ui.readout(outputs.sum, { size: 26 });
    return [...rows, instruments.addInput("term"), ui.ports(sum, { output: "sum" })];
  },
};
