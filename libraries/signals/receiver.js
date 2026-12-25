import { any, input, instruments, output, ui } from "@gemma/core";

const width = 168, height = 76, display = 34, y = display / 2;

const face = ({ ports: { value }, output }) => instruments.face(width, height, p => {
  p.well(0, 0, width, display);
  p.value(output("value"), { x: 10, y, width: width - 20, size: 18, shape: value?.shape });
}).child(ui.sign("receives", { top: display + 8 }));

export default {
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M2.6 5.4a7.4 7.4 0 0 0 10 10ZM7.6 10.4 11.5 6.5M12 6v0M7.6 13.6 9 16.5H4.5l.8-3.6M11.8 2.6a4 4 0 0 1 3.6 3.6"/>
  </svg>`,
  accent: "#61e3c2",
  name: "Receiver", description: "The value of a channel, wherever it is sent from",
  tags: ["wireless", "radio", "receive", "channel", "listen", "variable", "global", "share", "remote", "named"],
  config: { receives: null },
  inputs: ({ config }) => config.receives ? { value: input(any(), null, "The value on the channel.") } : {},
  outputs: ({ shapes }) => ({ value: output(shapes.value ?? any(), "What the transmitter of the channel sends now.") }),
  execute: ({ config, forward }) => ({ value: config.receives ? forward("value") : null }),
  display: context => [instruments.mount(ui.fixed(width, height, face(context)), {}, { value: y })],
};
