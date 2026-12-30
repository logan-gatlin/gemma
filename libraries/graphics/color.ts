import { all, gp, type Color as Tint, type Degrees, type Percent, type Pull, type Shade, type Vector2 } from "@gemma/core";
import { controlDrag, loose, plugged, shades } from "@gemma/core/internal.ts";
import { traced } from "./board.ts";
import { canvas, fader, field, moved, plate, row } from "@gemma/ui";

const { split, join, read, picked } = shades;
const side = 188, half = side / 2, reach = 78, top = half - reach, strip = 214, bar = 26;

const short = (n: number, places: number) => Number(n.toFixed(places));
const channelsOf = ({ hue, saturation, value }: Shade) => ({ hue: short(360 * hue, 2), saturation: short(saturation, 4), brightness: short(value, 4) });

type Row = {
  /** Which color of the rainbow it is, in degrees around the wheel. */
  hue: Degrees | null;
  /** How strong the color is, from 0 for gray to 1. */
  saturation: Percent | null;
  /** How bright the color is, from 0 for black to 1. */
  brightness: Percent | null;
  /** How solid the color is, from 0 for clear to 1. */
  opacity: Percent | null;
};

type Result = {
  /** Red, green, blue and opacity, each from 0 to 1. */
  color: Tint | null;
};

export default class Color {
  static meta = {
    name: "Color",
    description: "A color that you pick, opaque or see-through",
    tags: ["rgb", "hue", "alpha", "hsv", "saturation", "brightness", "opacity", "picker", "swatch", "colour"],
    icon: `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18">
      <circle cx="5.5" cy="12.5" r="4.5" fill="#ff766e"/>
      <circle cx="13.5" cy="12.5" r="4.5" fill="#66c6ff"/>
      <circle cx="9.5" cy="5.5" r="4.5" fill="#ffca69"/>
    </svg>`,
    accent: "#ff927d",
  };
  hue: Degrees = 30;
  saturation: Percent = 1;
  brightness: Percent = 1;
  opacity: Percent = 1;
  alpha = false;

  execute(given: readonly Row[]): Result[] {
    return given.map(({ hue, saturation, brightness, opacity }) => {
      const alpha = this.alpha ? opacity : 1;
      return { color: hue === null || saturation === null || brightness === null || alpha === null ? null
        : join({ hue: hue / 360, saturation, value: brightness }, alpha) };
    });
  }

  display({ hue, saturation, brightness }: Row) {
    const { outputs, index } = all<Color>(), color = outputs[index]?.color, alpha = this.alpha;
    const turn = (hue ?? 0) * Math.PI / 180, spot: Vector2 = [half + reach * (saturation ?? 0) * Math.cos(turn), half - reach * (saturation ?? 0) * Math.sin(turn)];
    const under = ({ from, dx, dy }: Pull) => {
      const across = (from.x + dx - half) / reach, up = (half - from.y - dy) / reach;
      const { hue, saturation } = channelsOf({ hue: (Math.atan2(up, across) / (2 * Math.PI) + 1) % 1, saturation: Math.min(1, Math.hypot(across, up)), value: 1 });
      return { hue, saturation };
    };
    const near = (pull: Pull) => pull.dx || pull.dy ? under({ ...pull, from: { x: spot[0], y: spot[1] } }) : { hue: hue ?? undefined, saturation: saturation ?? undefined };
    const typed = (pull: Pull) => {
      const exact = picked(pull), ink = exact ?? read(pull.value, color?.[3]), channels = split(ink);
      const shade = exact ? { hue: 360 * channels.hue, saturation: channels.saturation, brightness: channels.value } : channelsOf(channels);
      const showAlpha = alpha || [4, 8].includes(pull.value.trim().replace(/^#/, "").length);
      return {
        ...shade.saturation && { hue: shade.hue },
        ...shade.brightness && { saturation: shade.saturation },
        brightness: shade.brightness,
        ...alpha ? { opacity: ink[3] } : showAlpha && { alpha: true, opacity: ink[3] },
      };
    };
    const hex = color && gp.hex(alpha ? color : color.slice(0, 3)).toUpperCase();
    const wired = (["hue", "saturation", "brightness", ...alpha ? ["opacity"] : []]).every(key => plugged(key));
    const at = (alpha ? 149 : 122) / side;
    const face = plate(
      canvas(252, side, p => {
        const free = loose("brightness");
        p.circle(half, half, half, { fill: "wheel", cursor: "crosshair", onDrag: controlDrag(["hue", "saturation"], under) });
        const full = hue === null || saturation === null ? null : gp.hex(join({ hue: hue / 360, saturation, value: 1 }));
        if (full) p.circle(...spot, 9.5, { fill: "handle", color: color ? gp.hex([color[0], color[1], color[2]]) : full, cursor: "grab", onDrag: controlDrag(["hue", "saturation"], near) });
        p.rect(strip, top - 2, 8, 2 * reach + 4, { fill: "hole", opacity: free });
        p.rect(strip + 24, top - 2, 14, 2 * reach + 4, { fill: [full ?? "#828b8d", "#000000"], radius: 4 });
        p.rect(strip - 12, top - 12, 32, 2 * reach + 24, { cursor: "ns-resize", onDrag: ({ from, dy }) => ({ brightness: moved(1, from.y - top + dy, -1 / (2 * reach), { min: 0, max: 1 }) }) });
        if (brightness !== null) p.rect(strip - 12, top + 2 * reach * (1 - brightness) - 12, 32, 24, { fill: "handle", opacity: free, cursor: "ns-resize", onDrag: ({ dy }) => ({ brightness: moved(brightness, -dy, 1 / (2 * reach), { min: 0, max: 1 }) }) }, () =>
          p.path([[strip - 6, top + 2 * reach * (1 - brightness)], [strip + 14, top + 2 * reach * (1 - brightness)]], { stroke: "bright", width: 3 }));
        if (brightness !== null) traced(p, `M${strip + 21} ${top + 2 * reach * (1 - brightness)}h20`, 1 - free);
      }).ports({ input: "hue", at }).ports({ input: "saturation", at }).ports({ input: "brightness", at }),
      row(
        canvas(166, bar, p => p.show(color, 0, 0, 166, bar, "glass")),
        wired ? canvas(79, bar, p => {
          p.rect(0, 0, 79, bar, "glass");
          p.show(hex, 0, 0, 79, bar, { color: "cable", size: 12 });
        }) : gp.text(hex).center().size(79, bar).rounded(5).bg("#fffdf3")
          .edit("color").onPress(typed),
      ).ports({ output: "color" }),
      field("alpha", { label: "", names: ["Opaque", "Alpha"] }),
      alpha && fader("opacity"),
    );
    return alpha ? face : face.hide("opacity");
  }
}
