import { choice, createTexture, input, instruments, number, texture, ui, union } from "@gemma/core";
import { channels, coverage, cut } from "./pixels.js";
import { levels, monitors, pixels } from "./monitor.js";

export default {
  name: "Mask", accent: "#ff9ec4",
  description: "Keep the part of a picture that a mask covers",
  tags: ["matte", "alpha", "luminance", "luma", "stencil", "reveal", "feather", "invert", "cut out", "picture"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round">
    <rect x="1.8" y="2.6" width="14.4" height="12.8" rx="1.2" stroke-dasharray="2.2 2"/>
    <circle cx="9" cy="9" r="3.9" fill="currentColor"/>
  </svg>`,
  config: { channel: "Alpha", invert: false },
  validate: { channel: choice(...channels) },
  inputs: {
    image: texture(), mask: union(texture(), texture({ format: "r8" })),
    feather: input(number(), 0),
  },
  outputs: { image: texture() },
  execute({ inputs: { image, mask, feather }, config, connected }) {
    if (image === null || !connected.includes("mask")) return { image };
    if (mask === null || feather === null) return null;
    const { width, height } = image.texture;
    return { image: createTexture({ width, height }, () => {
      const picture = pixels(image);
      cut(picture, coverage(pixels(mask), picture, { ...config, feather }));
      return picture.data;
    }) };
  },
  display(context) {
    const { image, mask } = context.ports, feather = instruments.sample(context, "feather") ?? 0;
    const view = cutter => levels(pixels(cutter), (image.value ?? cutter).texture, { ...context.config, feather });
    return [
      monitors(context, {
        image: { label: "Image", picture: image.value, connected: image.connected },
        mask: { label: "Mask", picture: mask.value, view, connected: mask.connected },
      }),
      instruments.number(context, "feather", { label: "Feather", min: 0, step: 1, unit: "px" }),
      ui.row([instruments.bank("channel", channels), ui.toggle("invert", { label: "Invert" })]),
    ];
  },
};
