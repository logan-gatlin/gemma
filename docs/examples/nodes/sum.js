import { instruments, number, output, ui, variadic } from "@gemma/core";

export default {
  name: "Sum",
  description: "Add as many numbers as you like",
  inputs: { term: variadic(number(), null, "A number to add.") },
  outputs: { sum: output(number(), "All numbers together.") },
  execute({ inputs }) {
    const terms = Object.values(inputs);
    if (!terms.length || terms.includes(null)) return null;
    return { sum: terms.reduce((sum, term) => sum + term) };
  },
  display({ ports, output }) {
    const rows = Object.entries(ports).map(([name, { value }]) =>
      ui.ports(ui.readout(value), { input: name }));
    const sum = ui.readout(output("sum"), { size: 26 });
    return [...rows, instruments.addInput("term"), ui.ports(sum, { output: "sum" })];
  },
};
