import { gp, input, instruments, number, ui } from "@gemma/core";

export default {
  name: "Lamp",
  description: "Shines as bright as the number on a channel, from 0 to 1",
  channel: "receives",
  inputs: ({ receives }) => receives ? { value: input(number(), null, "From 0 to 1.") } : {},
  outputs: {},
  execute: () => ({}),
  display({ ports }) {
    const light = Math.max(0, Math.min(1, ports.value?.value ?? 0));
    const glass = instruments.face(168, 142, p => {
      p.well(0, 0, 168, 100);
      p.draw.circle(84, 50, 34, { fill: gp.fade("#f6c177", light) });
    });
    return [ui.fixed(168, 142, glass.child(ui.sign("receives", { top: 108 })))];
  },
};
