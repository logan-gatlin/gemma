import { boolean, instruments, role, ui } from "@gemma/core";

const ports = ["start", "reset"];

export const keys = {
  config: { startPressed: false, resetPressed: false },
  inputs: Object.fromEntries(ports.map(port => [port, role("optional", boolean())])),
  read: ({ inputs, config, previous, rises }) => ({
    held: inputs.start || config.startPressed,
    pressed: rises("start") || config.startPressed && !previous?.config.startPressed,
    reset: inputs.reset || config.resetPressed,
  }),
  display: (context, width) => ui.column(ports.map(port => {
    const binding = port + "Pressed", down = context.config[binding] || context.ports[port].value === true;
    return ui.ports(instruments.momentaryKey(binding, down, port, { width, red: port === "start" }), { input: port });
  })),
};
