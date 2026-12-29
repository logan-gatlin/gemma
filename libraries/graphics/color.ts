import { boolean, color, gp, input, number, output, rgba, setting, typeOf, type Pull, type Shade, type Vector2 } from "@gemma/core";
import { loose, shades, node } from "@gemma/core/internal.ts";
import { traced } from "./board.ts";
import { canvas, fader, field, moved, plate, row } from "@gemma/ui";

const { split, join, read, picked } = shades;
const side = 188, half = side / 2, reach = 78, top = half - reach, strip = 214, bar = 26;

const share = number({ min: 0, max: 1, unit: "%" });
const short = (n: number, places: number) => Number(n.toFixed(places));
const settings = ({ hue, saturation, value }: Shade) => ({ hue: short(360 * hue, 2), saturation: short(saturation, 4), brightness: short(value, 4) });

export default node({
  whole: "each",
  name: "Color",
  settings: ({ color: first }: { color?: readonly number[] | null }) => ({ color: setting(color(), rgba(1, 0.5, 0)), alpha: setting(boolean(), !!first && first[3] < 1) }),
  inputs({ color, alpha }) {
    const first = settings(split(color));
    return {
      hue: input(number({ unit: "°" }), first.hue, "Which color of the rainbow it is, in degrees around the wheel."),
      saturation: input(share, first.saturation, "How strong the color is, from 0 for gray to 1."),
      brightness: input(share, first.brightness, "How bright the color is, from 0 for black to 1."),
      ...alpha && { opacity: input(share, color[3], "How solid the color is, from 0 for clear to 1.") },
    };
  },
  outputs: { color: output(color(), "The color.") },
  execute({ hue, saturation, brightness, opacity, alpha }) {
    if (hue === null || saturation === null || brightness === null || alpha && opacity === null) return null;
    return { color: join({ hue: hue / 360, saturation, value: brightness }, alpha ? opacity! : 1) };
  },
  display({ alpha, hue, saturation, brightness }, { color }) {
    const turn = (hue ?? 0) * Math.PI / 180, spot: Vector2 = [half + reach * (saturation ?? 0) * Math.cos(turn), half - reach * (saturation ?? 0) * Math.sin(turn)];
    const under = ({ from, dx, dy }: Pull) => {
      const across = (from.x + dx - half) / reach, up = (half - from.y - dy) / reach;
      return settings({ hue: (Math.atan2(up, across) / (2 * Math.PI) + 1) % 1, saturation: Math.min(1, Math.hypot(across, up)), value: 1 });
    };
    const near = (pull: Pull) => pull.dx || pull.dy ? under({ ...pull, from: { x: spot[0], y: spot[1] } }) : { hue: hue ?? undefined, saturation: saturation ?? undefined };
    const typed = (part: keyof ReturnType<typeof settings> | "opacity") => (pull: Pull) => {
      const exact = picked(pull), ink = exact ?? read(pull.value, color?.[3]), channels = split(ink);
      const shade = exact ? { hue: 360 * channels.hue, saturation: channels.saturation, brightness: channels.value } : settings(channels);
      return part === "opacity" ? ink[3] : part === "hue" && !shade.saturation || part === "saturation" && !shade.brightness ? undefined : shade[part];
    };
    const hex = color && gp.hex(alpha ? color : color.slice(0, 3)).toUpperCase();
    const wired = (["hue", "saturation", "brightness", ...alpha ? ["opacity"] : []]).every(key => typeOf(key));
    return plate(
      canvas(252, side, p => {
        const free = loose("brightness");
        p.circle(half, half, half, { fill: "wheel", cursor: "crosshair", onDrag: { hue: pull => under(pull).hue, saturation: pull => under(pull).saturation } });
        const full = hue === null || saturation === null ? null : gp.hex(join({ hue: hue / 360, saturation, value: 1 }));
        if (full) p.circle(...spot, 9.5, { fill: "handle", color: color ? gp.hex([color[0], color[1], color[2]]) : full, cursor: "grab", onDrag: { hue: pull => near(pull).hue, saturation: pull => near(pull).saturation } });
        p.rect(strip, top - 2, 8, 2 * reach + 4, { fill: "hole", opacity: free });
        p.rect(strip + 24, top - 2, 14, 2 * reach + 4, { fill: [full ?? "#828b8d", "#000000"], radius: 4 });
        p.rect(strip - 12, top - 12, 32, 2 * reach + 24, { cursor: "ns-resize", onDrag: { brightness: ({ from, dy }) => moved(1, from.y - top + dy, -1 / (2 * reach), { min: 0, max: 1 }) } });
        if (brightness !== null) p.rect(strip - 12, top + 2 * reach * (1 - brightness) - 12, 32, 24, { fill: "handle", opacity: free, cursor: "ns-resize", onDrag: { brightness: ({ dy }) => moved(brightness, -dy, 1 / (2 * reach), { min: 0, max: 1 }) } }, () =>
          p.path([[strip - 6, top + 2 * reach * (1 - brightness)], [strip + 14, top + 2 * reach * (1 - brightness)]], { stroke: "bright", width: 3 }));
        if (brightness !== null) traced(p, `M${strip + 21} ${top + 2 * reach * (1 - brightness)}h20`, 1 - free);
      }),
      row(
        canvas(166, bar, p => p.show(color, 0, 0, 166, bar, "glass")),
        wired ? canvas(79, bar, p => {
          p.rect(0, 0, 79, bar, "glass");
          p.show(hex, 0, 0, 79, bar, { color: "cable", size: 12 });
        }) : gp.text(hex).center().size(79, bar).rounded(5).bg("#fffdf3")
          .edit("color").onPress({ hue: typed("hue"), saturation: typed("saturation"), brightness: typed("brightness"), alpha: ({ value }) => alpha || [4, 8].includes(value.trim().replace(/^#/, "").length), color: pull => picked(pull) ?? (alpha ? undefined : read(pull.value)), ...alpha && { opacity: typed("opacity") } }),
      ).ports({ output: "color" }),
      field("alpha", { label: "", names: ["Opaque", "Alpha"] }), alpha && fader("opacity"),
    );
  },
  description: "A color that you pick, opaque or see-through",
  tags: ["rgb", "hue", "alpha", "hsv", "saturation", "brightness", "opacity", "picker", "swatch", "colour"],
  icon: `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18">
    <circle cx="5.5" cy="12.5" r="4.5" fill="#ff766e"/>
    <circle cx="13.5" cy="12.5" r="4.5" fill="#66c6ff"/>
    <circle cx="9.5" cy="5.5" r="4.5" fill="#ffca69"/>
  </svg>`,
  accent: "#ff927d",
});
