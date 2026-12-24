export default {
  inputs: { count: boolean(), reset: boolean() },
  outputs: { value: number() },
  display: context => [
    ui.terminals(instruments.counter(context.output("value")), {
      inputs: { count: "Count", reset: "Reset" },
      outputs: { value: "Value" },
    }),
  ],
};
