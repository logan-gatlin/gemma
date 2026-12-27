import { boolean, input, optional, setting } from "@gemma/core";
import { rises, runKey } from "@gemma/core/internal.ts";

const ports = ["start", "reset"] as const;
type Way = typeof ports[number];
type Pressed = { readonly [K in `${Way}Pressed`]: boolean };
type Given = Pressed & { readonly [K in Way]?: boolean | null };

export const key = (port: Way, down: boolean, width: number) => runKey(port, down, width).ports({ input: port });

export const keys = {
  settings: { startPressed: setting(boolean(), false), resetPressed: setting(boolean(), false) },
  inputs: {
    start: input(optional(boolean()), null, "Starts a run when this turns on, and repeats it while it stays on."),
    reset: input(optional(boolean()), null, "Stops the run and sets it back while this is on."),
  },
  read: (given: Given, last: Partial<Given>) => ({
    held: given.start || given.startPressed,
    pressed: rises(given, last, "start") || given.startPressed && !last.startPressed,
    reset: given.reset || given.resetPressed,
  }),
  display: (given: Given, width: number) => ports.map(port => key(port, given[`${port}Pressed`] || given[port] === true, width)),
};
