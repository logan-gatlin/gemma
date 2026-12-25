import { clamp, color, gp, input, instruments, number, output, ui } from "@gemma/core";

const width = 252, height = 40, switchWidth = 82, gap = 4, sliderWidth = width - switchWidth - gap;

function alphaSwitch(on) {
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

const parts = ["hue", "saturation", "brightness"];
const mixed = (hue, saturation, brightness) => ({ hue: hue / 360 - Math.floor(hue / 360), saturation: clamp(saturation), value: clamp(brightness) });
const short = (n, places) => Number(n.toFixed(places));
const settings = ({ hue, saturation, value }) => ({ hue: short(360 * hue, 2), saturation: short(saturation, 4), brightness: short(value, 4) });
const given = ([r, g, b, opacity]) => ({ ...settings(instruments.splitColor([r, g, b])), ...(opacity !== undefined && { alpha: true, opacity }) });

export default {
  name: "Color",
  config: { alpha: false },
  inputs: {
    hue: input(number(), 30, "Which color of the rainbow it is, in degrees around the wheel."),
    saturation: input(number(), 1, "How strong the color is, from 0 for gray to 1."),
    brightness: input(number(), 1, "How bright the color is, from 0 for black to 1."),
    opacity: input(number(), 1, "How solid the color is, from 0 for clear to 1."),
  },
  when: { opacity: ({ config }) => config.alpha },
  outputs: ({ config }) => ({ color: output(color(config.alpha ? 4 : 3), "The color.") }),
  execute({ config: { alpha }, inputs: { hue, saturation, brightness, opacity } }) {
    if ([hue, saturation, brightness, alpha ? opacity : 1].includes(null)) return null;
    const color = instruments.joinColor(mixed(hue, saturation, brightness));
    return { color: alpha ? [...color, clamp(opacity)] : color };
  },
  settingsFor: ({ value }) => Array.isArray(value) && [3, 4].includes(value.length) && value.every(Number.isFinite) ? given(value.map(n => clamp(n))) : null,
  actions: {
    type({ text, config }) {
      const color = instruments.readHex(text), typed = given(color), { hue, saturation } = config;
      return { ...typed, ...(!typed.saturation && { hue }), ...(!typed.brightness && { saturation }) };
    },
    turn(event) {
      const { connected, start, data: part } = event, held = parts.map(key => start[key]);
      const spot = held.every(Number.isFinite) && instruments.moveColor(mixed(...held), event, part, connected.includes("hue") ? held[0] / 360 : undefined);
      return spot ? settings(spot) : {};
    },
    slideOpacity: event => ({ opacity: instruments.slid(event, event.start.opacity, { width: sliderWidth }) ?? event.start.opacity }),
  },
  display(context) {
    const { config: { alpha }, ports } = context, values = parts.map(key => instruments.sample(context, key));
    const opacity = alpha ? instruments.sample(context, "opacity") : context.config.opacity, driven = alpha && ports.opacity.connected;
    const color = values.includes(null) ? null : mixed(...values), solid = color && instruments.joinColor(color);
    const wheel = instruments.colorWheel(context, "hue", {
      color, code: alpha ? solid && opacity !== null ? [...solid, clamp(opacity)] : null : solid, action: "turn", type: "type",
      wired: { hue: ports.hue.connected, saturation: ports.saturation.connected, value: ports.brightness.connected },
    });
    const slider = instruments.opacityFace([...solid ?? [0, 0, 0], clamp(opacity ?? 0)], { width: sliderWidth, off: !alpha || opacity === null, wired: driven });
    const face = gp.div().relative().size(width, 281).child(wheel).child(alphaSwitch(alpha).size(switchWidth, height).absolute().left(0).top(241))
      .child(slider.onDrag(alpha && !driven && ui.action("slideOpacity")).size(sliderWidth, height).absolute().left(switchWidth + gap).top(241));
    return [instruments.mount(ui.fixed(width, 281, face), { hue: 40, saturation: 94, brightness: 148, opacity: 261 }, { color: 215 })];
  },
  description: "A color that you pick, opaque or see-through",
  tags: ["rgb", "hue", "alpha", "hsv", "saturation", "brightness", "opacity", "picker", "colour"],
  icon: `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18">
    <circle cx="5.5" cy="12.5" r="4.5" fill="#ff766e"/>
    <circle cx="13.5" cy="12.5" r="4.5" fill="#66c6ff"/>
    <circle cx="9.5" cy="5.5" r="4.5" fill="#ffca69"/>
  </svg>`,
  accent: "#ff927d",
};
