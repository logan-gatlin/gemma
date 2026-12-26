import { instruments, number, output, ui } from "@gemma/core";

function dial(seconds) {
  return instruments.screen(140, ({ draw, width, height }) => {
    const x = width / 2, y = height / 2, angle = (2 * Math.PI * seconds) / 60;
    draw.circle(x, y, 58, { stroke: "#4f7f77", strokeWidth: 2 });
    draw.line(x, y, x + 50 * Math.sin(angle), y - 50 * Math.cos(angle), {
      color: "#78edcb",
      width: 3,
    });
  });
}

export default {
  name: "Second Hand",
  description: "A hand that goes around once a minute",
  outputs: { seconds: output(number(), "The seconds since the project began to run.") },
  execute() {
    return { seconds: performance.now() / 1000 };
  },
  display({ outputs }) {
    return [ui.ports(dial(outputs.seconds), { output: "seconds" })];
  },
};
