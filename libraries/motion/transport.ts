import { boolean, input, optional, setting } from "@gemma/core";
import { rises } from "@gemma/core/internal.ts";
import { canvas } from "@gemma/ui";

const ports = ["start", "reset"] as const;
type Way = typeof ports[number];
type Pressed = { readonly [K in `${Way}Pressed`]: boolean };
type Given = Pressed & { readonly [K in Way]?: boolean | null };

export const key = (port: Way, down: boolean, width: number) => canvas(width, 34, p => {
  const x = width / 2, y = down ? 19 : 16, play = port === "start";
  p.rect(0, 0, width, 34, { fill: down ? "down" : "key", color: play ? "#c5261e" : undefined });
  p.path(play ? `M${x - 5} ${y - 7}l12 7 -12 7Z` : `M${x + 6} ${y - 7}l-10 7 10 7ZM${x - 7} ${y - 7}h2.5v14h-2.5Z`, { fill: play ? "#ffffff" : "bright" });
}).onDrag({ [port + "Pressed"]: ({ held }) => held }).cursor("pointer").ports({ input: port });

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
