import { any, input, instruments, ui } from "@gemma/core";

const width = 168, height = 76, display = 34, y = display / 2;

const face = ({ ports: { value } }) => instruments.face(width, height, p => {
  p.well(0, 0, width, display);
  p.value(value.value, { x: 10, y, width: width - 20, size: 18, shape: value.shape });
}).child(ui.sign("transmits", { top: display + 8 }));

export default {
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M9 7.5 5.5 16M9 7.5 12.5 16M6.7 13h4.6M9 6v0M5.9 9a4.2 4.2 0 0 1 0-6M12.1 9a4.2 4.2 0 0 0 0-6M3.3 11a7.6 7.6 0 0 1 0-10M14.7 11a7.6 7.6 0 0 0 0-10"/>
  </svg>`,
  accent: "#61e3c2",
  name: "Transmitter", description: "Send a value on a channel, to every receiver tuned to it",
  tags: ["wireless", "radio", "send", "channel", "broadcast", "variable", "global", "share", "remote", "named"],
  config: { transmits: null },
  inputs: { value: input(any(), null, "The value to send.") },
  outputs: {},
  execute: () => ({}),
  display: context => [instruments.mount(ui.fixed(width, height, face(context)), { value: y })],
};
