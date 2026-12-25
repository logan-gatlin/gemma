import { gp, input, instruments, number, output, ui } from "@gemma/core";

const gravity = 9.81, wide = 50, high = 25;

function plot(angle, speed) {
  return instruments.screen(110, ({ graticule, trace, lamp, note, text, width, height }) => {
    const left = 8, right = width - 8, floor = height - 20, top = 8;
    graticule(left, top, right, floor, 10, 5);
    text(`${wide} m`, right, height - 6, instruments.low, 11, "end");
    if (angle === null || speed === null) return note("—");
    const turn = (angle * Math.PI) / 180, time = (2 * speed * Math.sin(turn)) / gravity;
    const places = Array.from({ length: 41 }, (_, i) => {
      const t = (time * i) / 40, x = speed * Math.cos(turn) * t;
      const y = speed * Math.sin(turn) * t - (gravity / 2) * t * t;
      return [left + ((right - left) * x) / wide, floor - ((floor - top) * y) / high];
    });
    trace(gp.trail(places), instruments.mint);
    lamp(true, ...places.at(-1), 4, instruments.amber);
  });
}

export default {
  name: "Throw",
  description: "How far a ball flies when nothing slows it down",
  accent: "#ffb45f",
  inputs: {
    angle: input(number(), 45, "How steep it flies off, in degrees."),
    speed: input(number(), 20, "How fast it flies off, in meters a second."),
  },
  outputs: { distance: output(number(), "How far it comes down again, in meters.") },
  execute({ inputs: { angle, speed } }) {
    if (angle === null || speed === null) return null;
    const turn = (angle * Math.PI) / 180;
    return { distance: (speed ** 2 * Math.sin(2 * turn)) / gravity };
  },
  display(context) {
    const { ports, output } = context;
    return [
      ui.ports(plot(ports.angle.value, ports.speed.value), { output: "distance" }),
      ui.ports(instruments.encoder(context, "angle", { unit: "°", min: 0, max: 90, step: 1 }), {
        input: "angle",
      }),
      ui.number("speed", { unit: "m/s", min: 0, max: 22, step: 0.5, span: [0, 22] }),
      ui.readout(output("distance"), { unit: "m" }),
    ];
  },
};
