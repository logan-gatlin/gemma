import { plugged } from "@gemma/core/internal.ts";
import { all, type Picture, type Names } from "@gemma/core";
import { field, plate } from "@gemma/ui";
import { levels, monitors } from "./monitor.ts";
import { later, toneOf, tonesOf } from "./pass.ts";
import { laid } from "./pixels.ts";
import { foreseePass, pass } from "./shading.ts";

const code = (level: string, invert: boolean) => `input image: texture;
input mask: texture;
${laid}
fn draw(at: vec2f) -> vec4f {
  let c = laid(mask, at);
  let level = saturate(${level});
  return textureLoad(image, vec2i(at), 0) * ${invert ? "(1 - level)" : "level"};
}`;

type Row = {
  /** The picture to cut out. */
  image: Picture | null;
  /** The picture whose solid or bright parts are kept. */
  mask: Picture | null;
  /** Cuts out what the mask covers instead of keeping it. */
  invert: boolean & Names<["Keep","Cut out"]> | null;
};

type Result = {
  /** The cut-out picture. */
  image: Picture | null;
};

export default class Mask {
  static meta = {
    name: "Mask", accent: "#ff9ec4",
    description: "Keep the part of a picture that a mask covers",
    tags: ["matte", "alpha", "luminance", "luma", "stencil", "reveal", "wipe", "invert", "cut out", "picture", "track matte", "inside", "shape", "clip"],
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round">
      <rect x="1.8" y="2.6" width="14.4" height="12.8" rx="1.2" stroke-dasharray="2.2 2"/>
      <circle cx="9" cy="9" r="3.9" fill="currentColor"/>
    </svg>`,
  };
  invert: boolean & Names<["Keep","Cut out"]> = false;
  channel: "Alpha" | "Luminance" = "Alpha";

  execute(rows: readonly Row[]): Result[] {
    const { channel } = this;
    return rows.map(({ image, mask, invert }) => {
      if (image === null || !plugged("mask")) return { image };
      const colored = channel === "Alpha" ? "c.a" : undefined;
      foreseePass(() => tonesOf(colored).flatMap(level => [true, false].map(invert => code(level, invert))));
      if (mask === null || invert === null) return { image: null };
      return { image: later(image, [mask], () => pass(code(toneOf(mask, colored), invert), { image, mask }).image) };
    });
  }

  display({ image, mask, invert }: Row) {
    const { outputs, index } = all<Mask>(), result = outputs[index]?.image;
    const cut = mask && levels(mask, image ?? mask, { channel: this.channel, invert: invert ?? false });
    return plate(monitors(result, { image, mask: cut }), field("invert"), field("channel", { label: "" }));
  }
}
