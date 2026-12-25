import { boolean, gp, input, instruments, ui } from "@gemma/core";

const ports = ["start", "reset"];
const signs = {
  start: ({ draw }, x, y, fill) => draw.path(gp.trail([[x - 5, y - 6], [x + 6, y], [x - 5, y + 6]], true), { fill }),
  reset: ({ draw }, x, y, fill) => draw.path(gp.trail([[x + 6, y - 6], [x - 3, y], [x + 6, y + 6]], true) + `M${x - 6} ${y - 6}h2.4v12h-2.4Z`, { fill }),
};

export const key = (port, down, width) =>
  instruments.springKeys([[ui.hold(port + "Pressed"), signs[port], false, { tone: port === "start" ? "red" : "white", down }]], { width });

export const keys = {
  config: { startPressed: false, resetPressed: false },
  inputs: {
    start: input(boolean(), null, "Starts a run when this turns on, and repeats it while it stays on.", { role: "optional" }),
    reset: input(boolean(), null, "Stops the run and sets it back while this is on.", { role: "optional" }),
  },
  read: ({ inputs, config, previous, rises }) => ({
    held: inputs.start || config.startPressed,
    pressed: rises("start") || config.startPressed && !previous?.config.startPressed,
    reset: inputs.reset || config.resetPressed,
  }),
  display: (context, width) => ui.column(ports.map(port => {
    const down = context.config[port + "Pressed"] || context.ports[port].value === true;
    return ui.ports(key(port, down, width), { input: port });
  })),
};
