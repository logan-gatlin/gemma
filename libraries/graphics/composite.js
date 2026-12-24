import { choice, createTexture, input, instruments, number, texture, ui } from "@gemma/core";
import { layer, modes } from "./pixels.js";
import { monitors, pixels } from "./monitor.js";

export default {
  name: "Composite", accent: "#ff9ec4",
  description: "Lay one picture over another",
  tags: ["over", "merge", "blend", "layer", "add", "multiply", "opacity", "fade", "overlay", "picture"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round">
    <path d="M6 5.6V2h10.2v9h-3.6"/>
    <rect x="1.8" y="5.6" width="10.8" height="10.4" rx="1" fill="currentColor" fill-opacity="0.35"/>
  </svg>`,
  inputs: {
    foreground: texture(), background: texture(),
    opacity: input(number(), 1), mode: input(choice(...modes), "Over"),
  },
  outputs: { image: texture() },
  execute({ inputs: { foreground, background, opacity, mode } }) {
    if (foreground === null) return { image: background };
    if (opacity === null || mode === null) return null;
    const { width, height } = (background ?? foreground).texture;
    return { image: createTexture({ width, height }, () => {
      const front = pixels(foreground);
      const frame = background ? pixels(background) : { width, height, data: new Uint8Array(front.data.length) };
      layer(frame, front, mode, opacity);
      return frame.data;
    }) };
  },
  display(context) {
    const { foreground, background } = context.ports;
    return [
      monitors(context, {
        foreground: { label: "Foreground", picture: foreground.value, connected: foreground.connected },
        background: { label: "Background", picture: background.value, connected: background.connected },
      }),
      ui.slider("opacity", { label: "Opacity", min: 0, max: 1, step: 0.01 }),
      instruments.bank("mode", modes),
    ];
  },
};
