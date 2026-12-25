import { boolean, gp, input, instruments, ui } from "@gemma/core";

const ports = ["start", "reset"], height = 34;
const looks = {
  start: {
    marks: [[[-5, -6], [6, 0], [-5, 6]]], ink: "#ffffff", side: "#721714",
    up: ["#da4137", "#ae211e", "#ff9283"], down: ["#891a19", "#bd302a", "#771715"],
  },
  reset: {
    marks: [[[6, -6], [-3, 0], [6, 6]], [[-6, -6], [-3.6, -6], [-3.6, 6], [-6, 6]]], ink: instruments.ink, side: "#828481",
    up: ["#fffef8", "#deded7", "#ffffff"], down: ["#b4b7b5", "#dddeda", "#888f90"],
  },
};

export function key(port, down, width) {
  const { marks, ink, side, ...states } = looks[port], [light, dark, edge] = states[down ? "down" : "up"], { linear } = gp;
  const cap = instruments.face(width, height, ({ draw }) => {
    const y = instruments.travel(port, down ? 5 : 2, down ? 85 : 215);
    draw.rect(0, 0, width, height, { radius: 7, fill: linear("#727b7e", "#ffffff") });
    draw.rect(1, 1, width - 2, height - 2, { radius: 6, fill: "#24292c" });
    draw.rect(3, y, width - 6, 30 - y, { radius: 4, fill: side });
    draw.rect(3, y, width - 6, 25, { radius: 4, fill: linear(light, dark), stroke: edge, strokeWidth: 0.8 });
    draw.path(marks.map(points => gp.trail(points.map(([dx, dy]) => [width / 2 + dx, y + 12.5 + dy]), true)).join(""), { fill: ink });
  });
  return ui.fixed(width, height, cap.onPress(ui.hold(port + "Pressed")));
}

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
