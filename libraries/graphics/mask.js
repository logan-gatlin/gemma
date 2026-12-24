import { boolean, choice, createTexture, input, instruments, mediaError, number, texture } from "@gemma/core";
import { channels, coverage, cut, stencil } from "./pixels.js";
import { levels, monitors, pixels } from "./monitor.js";

export default {
  name: "Mask", accent: "#ff9ec4",
  description: "Keep the part of a picture that a mask covers",
  tags: ["matte", "alpha", "luminance", "luma", "stencil", "reveal", "feather", "invert", "cut out", "picture"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round">
    <rect x="1.8" y="2.6" width="14.4" height="12.8" rx="1.2" stroke-dasharray="2.2 2"/>
    <circle cx="9" cy="9" r="3.9" fill="currentColor"/>
  </svg>`,
  config: { channel: "Alpha" },
  validate: { channel: choice(...channels) },
  inputs: {
    image: texture(), mask: texture(),
    feather: input(number(), 0), invert: input(boolean(), false),
  },
  outputs: { image: texture() },
  execute({ inputs: { image, mask, feather, invert }, config: { channel }, connected }) {
    if (image === null || !connected.includes("mask")) return { image };
    if ([mask, feather, invert].includes(null)) return null;
    const { width, height } = image.texture;
    return { image: createTexture({ width, height }, () => {
      const picture = pixels(image);
      cut(picture, coverage(stencil(mask, channel, pixels), picture, { feather, invert }));
      return picture.data;
    }) };
  },
  display(context) {
    const { image, mask } = context.ports, [feather, invert] = ["feather", "invert"].map(key => instruments.sample(context, key));
    const view = cutter => mediaError(cutter) ? cutter : levels(cutter, (image.value ?? cutter).texture, { ...context.config, feather: feather ?? 0, invert: invert ?? false });
    return [
      monitors(context, { image: image.value, mask: mask.value && view(mask.value) }),
      instruments.number(context, "feather", { min: 0, step: 1, unit: "px" }),
      instruments.bank("invert", [false, true]),
      instruments.bank("channel", channels),
    ];
  },
};
