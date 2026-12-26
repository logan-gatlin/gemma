import { boolean, gp, input, instruments, ui, type Face, type Port, type Tools, optional, setting } from "@gemma/core";

const ports = ["start", "reset"] as const;
type Way = typeof ports[number];
type Pressed = { readonly [K in `${Way}Pressed`]: boolean };
interface Run {
  readonly inputs: { readonly [K in Way]?: boolean | null };
  readonly config: Pressed;
  readonly previous: { readonly config: Pressed } | null;
  rises(input: Way): boolean;
}
const signs = {
  start: ({ draw }: Tools, x: number, y: number, fill: string) => draw.path(gp.trail([[x - 5, y - 6], [x + 6, y], [x - 5, y + 6]], true), { fill }),
  reset: ({ draw }: Tools, x: number, y: number, fill: string) => draw.path(gp.trail([[x + 6, y - 6], [x - 3, y], [x + 6, y + 6]], true) + `M${x - 6} ${y - 6}h2.4v12h-2.4Z`, { fill }),
};

export const key = (port: Way, down: boolean, width: number) =>
  instruments.springKeys([[ui.hold(port + "Pressed"), signs[port], false, { tone: port === "start" ? "red" : "white", down }]], { width });

export const keys = {
  settings: { startPressed: setting(boolean(), false), resetPressed: setting(boolean(), false) },
  inputs: {
    start: input(optional(boolean()), null, "Starts a run when this turns on, and repeats it while it stays on."),
    reset: input(optional(boolean()), null, "Stops the run and sets it back while this is on."),
  },
  read: ({ inputs, config, previous, rises }: Run) => ({
    held: inputs.start || config.startPressed,
    pressed: rises("start") || config.startPressed && !previous?.config.startPressed,
    reset: inputs.reset || config.resetPressed,
  }),
  display: (context: Face<Pressed, { readonly [K in Way]: Port<boolean> }>, width: number) => ui.column(ports.map(port => {
    const down = context.config[`${port}Pressed`] || context.ports[port].value === true;
    return ui.ports(key(port, down, width), { input: port });
  })),
};
