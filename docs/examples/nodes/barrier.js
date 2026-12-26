import {
  any, array, boolean, gp, input, instruments, output, typeOf, ui, union,
} from "@gemma/core";
import { forward } from "@gemma/core/internal.ts";

const width = 212, height = 92, post = [30, 60], long = 166;

function barrier(open) {
  const angle = instruments.travel("arm", open ? 70 : 0, 500);
  const turn = (angle * Math.PI) / 180;
  const place = reach => [
    post[0] + reach * Math.cos(turn),
    post[1] - reach * Math.sin(turn),
  ];
  return instruments.face(width, height, ({ draw, line, disc, cast }) => {
    const fill = gp.linear("#5a656a", "#2c3539");
    draw.rect(16, 52, 28, 36, { radius: 4, fill, shadow: cast(2) });
    line(...place(0), ...place(long), "#f4f1e6", 9);
    for (let i = 1; i < 8; i += 2) line(...place(i * 21), ...place((i + 1) * 21 - 6), "#d8412f", 9);
    disc(...post, 9);
  }).overflowHidden();
}

export default {
  name: "Barrier",
  description: "Let a value through only while it is open",
  accent: "#d8412f",
  inputs: {
    value: input(union(any(), array(any())), null, "What stands in front of it."),
    open: input(boolean({ names: ["Closed", "Open"] }), false, "Whether it goes through."),
  },
  outputs: () => ({ value: output(typeOf("value"), "The value, while it is open.") }),
  execute({ open }) {
    return { value: open ? forward("value") : null };
  },
  display({ ports }) {
    const drawing = ui.fixed(width, height, barrier(ports.open.value));
    return [
      ui.ports(drawing, { input: "value", output: "value" }),
      ui.select("open"),
    ];
  },
};
