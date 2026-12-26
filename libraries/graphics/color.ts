import { color, gp, input, instruments, node, number, output, ui, type Color, type Shade, type Vector3, type Vector4, setting, boolean } from "@gemma/core";
import { filled } from "@gemma/core/internal.ts";
import { colorOf } from "./stops.ts";

const width = 252, height = 40, switchWidth = 82, gap = 4, sliderWidth = width - switchWidth - gap;

function alphaSwitch(on: boolean) {
  const panel = instruments.face(switchWidth, height, ({ draw, text, width }) => {
    const cap = 49, stroke = width - 6 - cap;
    const x = 3 + instruments.travel("alpha", on ? stroke : 0);
    draw.rect(0, 5, width, 29, { radius: 6, fill: gp.linear("#737c7e", "#ffffff") });
    draw.rect(1, 6, width - 2, 27, { radius: 5, fill: gp.linear("#101517", "#363e40") });
    draw.rect(3, 8, width - 6, 23, { radius: 3, fill: on ? "#17423c" : "#252c2f" });
    text("ON", 3 + stroke / 2, 23, instruments.mint, 11);
    text("OFF", 3 + cap + stroke / 2, 23, "#c2cbcc", 11);

    draw.rect(x, 8, cap, 23, { radius: 4, fill: "#888a84", shadow: { y: 1, blur: 2, color: "#00000099" } });
    draw.rect(x, 8, cap, 21, { radius: 4, fill: gp.linear("#fffef8", "#cdcdc5"), stroke: "#f6f5ee", strokeWidth: 0.7 });
    text("Alpha", x + cap / 2, 23, instruments.ink, 13);
  });
  return panel.onPress(ui.flip("alpha"));
}

const share = number({ min: 0, max: 1, unit: "%" });
const black: Vector3 = [0, 0, 0];
const parts = ["hue", "saturation", "brightness"] as const;
const mixed = (hue: number, saturation: number, brightness: number) => ({ hue: hue / 360 - Math.floor(hue / 360), saturation, value: brightness });
const short = (n: number, places: number) => Number(n.toFixed(places));
const settings = ({ hue, saturation, value }: Shade) => ({ hue: short(360 * hue, 2), saturation: short(saturation, 4), brightness: short(value, 4) });
const given = ([r, g, b, opacity]: Color) => ({ ...settings(instruments.splitColor([r, g, b])), ...(opacity !== undefined && { alpha: true, opacity }) });

export default node({
  name: "Color",
  types: {} as { data: { turn: string } },
  settings: ({ color: first = [] }) => ({ color: setting(color(), [1, 0.5, 0]), alpha: setting(boolean(), first.length > 3) }),
  inputs({ color: [r, g, b, opacity = 1], alpha }) {
    const first = settings(instruments.splitColor([r, g, b]));
    return {
      hue: input(number({ unit: "°" }), first.hue, "Which color of the rainbow it is, in degrees around the wheel."),
      saturation: input(share, first.saturation, "How strong the color is, from 0 for gray to 1."),
      brightness: input(share, first.brightness, "How bright the color is, from 0 for black to 1."),
      ...alpha && { opacity: input(share, opacity, "How solid the color is, from 0 for clear to 1.") },
    };
  },
  outputs: ({ alpha }) => ({ color: output(colorOf(alpha), "The color.") }),
  execute({ hue, saturation, brightness, opacity, alpha }) {
    if (hue === null || saturation === null || brightness === null || alpha && opacity === null) return null;
    const solid = instruments.joinColor(mixed(hue, saturation, brightness)), color: Vector3 | Vector4 = alpha ? [...solid, opacity ?? 1] : solid;
    return { color };
  },
  actions: {
    type({ text, config }) {
      const typed = given(instruments.readHex(text)), { hue, saturation } = config;
      return { ...typed, ...(!typed.saturation && { hue }), ...(!typed.brightness && { saturation }) };
    },
    turn(event) {
      const { connected, start, data: part } = event;
      const spot = filled(start, ...parts) && instruments.moveColor(mixed(start.hue, start.saturation, start.brightness), event, part, connected.includes("hue") ? start.hue / 360 : undefined);
      return spot ? settings(spot) : {};
    },
    slideOpacity: event => ({ opacity: instruments.slid(event, event.start.opacity ?? 1, { width: sliderWidth }) ?? event.start.opacity ?? 1 }),
  },
  display(context) {
    const { config: { alpha }, ports } = context, now = instruments.samples(context, parts);
    const opacity = alpha ? instruments.sample(context, "opacity") : context.config.opacity, driven = alpha && !!ports.opacity.connected;
    const color = filled(now) ? mixed(now.hue, now.saturation, now.brightness) : null, solid = color && instruments.joinColor(color);
    const wheel = instruments.colorWheel(context, "hue", {
      color, code: alpha ? solid && opacity != null ? [...solid, opacity] : null : solid, action: "turn", type: "type",
      wired: { hue: ports.hue.connected, saturation: ports.saturation.connected, value: ports.brightness.connected },
    });
    const slider = instruments.opacityFace([...solid ?? black, opacity ?? 0], { width: sliderWidth, off: !alpha || opacity == null, wired: driven });
    const face = gp.div().relative().size(width, 281).child(wheel).child(alphaSwitch(alpha).size(switchWidth, height).absolute().left(0).top(241))
      .child(slider.onDrag(alpha && !driven && ui.action("slideOpacity")).size(sliderWidth, height).absolute().left(switchWidth + gap).top(241));
    return [instruments.mount(ui.fixed(width, 281, face), { hue: 40, saturation: 94, brightness: 148, opacity: 261 }, { color: 215 })];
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
