import { array, boolean, gp, instruments, number, ui, vector } from "@gemma/core";
import { source } from "./source.js";

const channels = array(number(), 3);
const height = 40, switchWidth = 82, gap = 4, sliderWidth = 252 - switchWidth - gap;
const end = 14, travel = sliderWidth - 2 * end;
const clamp = n => Math.max(0, Math.min(1, n));

function alphaSwitch(on) {
  const panel = instruments.face(switchWidth, height, ({ draw, text, width }) => {
    const cap = 49, stroke = width - 6 - cap;
    const x = 3 + instruments.travel("alpha", on ? stroke : 0);
    draw.rect(0, 5, width, 29, { radius: 6, fill: gp.linear("#737c7e", "#ffffff") });
    draw.rect(1, 6, width - 2, 27, { radius: 5, fill: gp.linear("#101517", "#363e40") });
    draw.rect(3, 8, width - 6, 23, { radius: 3, fill: on ? "#17423c" : "#252c2f" });
    text(3 + stroke / 2, 23, "ON", instruments.mint, 11);
    text(3 + cap + stroke / 2, 23, "OFF", "#c2cbcc", 11);

    draw.rect(x, 8, cap, 23, { radius: 4, fill: "#888a84", shadow: { y: 1, blur: 2, color: "#00000099" } });
    draw.rect(x, 8, cap, 21, { radius: 4, fill: gp.linear("#fffef8", "#cdcdc5"), stroke: "#f6f5ee", strokeWidth: 0.7 });
    text(x + cap / 2, 23, "Alpha", instruments.ink, 13);
  });
  return ui.fixed(switchWidth, height, panel.cursor("pointer").onPress(ui.flip("alpha")));
}

function opacitySlider({ alpha, color, opacity }) {
  const panel = instruments.face(sliderWidth, height, ({ draw, line }) => {
    const rgb = "#" + color.map(c => Math.round(255 * clamp(c)).toString(16).padStart(2, "0")).join("");
    const tint = alpha ? rgb : "#828b8d";
    draw.rect(end - 3, 10, travel + 6, 19, { radius: 4, fill: gp.linear("#6e7678", "#ffffff") });
    draw.rect(end - 2, 11, travel + 4, 16, { radius: 3, fill: "#161c1d" });
    draw.rect(end, 13, travel, 12, { fill: alpha ? "#e9ebeb" : "#d1d5d5" });
    for (let i = 0; i < travel / 6; i++) {
      draw.rect(end + i * 6, 13 + (i % 2) * 6, 6, 6, { fill: alpha ? "#969fa2" : "#a9b0b1" });
    }
    draw.rect(end, 13, travel, 12, { fill: gp.linear(tint + "00", tint, 90) });
    for (let i = 0; i <= 10; i++) {
      const x = end + travel * i / 10;
      line(x, 7, x, i % 5 ? 5 : 2, alpha ? "#424b50" : "#828b8d");
    }

    const x = end + opacity * travel;
    draw.rect(x - 10, 6, 20, 27, {
      radius: 3, fill: gp.linear("#51595b", "#14191b"), shadow: { y: 2, blur: 2, color: "#0b101384" },
    });
    for (const edge of [x - 10, x + 4.5]) {
      draw.rect(edge, 6, 5.5, 25.5, { radius: 2.6, fill: gp.linear("#80888b", "#2b3033"), stroke: "#171d1f", strokeWidth: 0.8 });
    }
    draw.rect(x - 1.5, 6, 3, 25.5, { fill: alpha ? instruments.ivory : "#9da6a7" });
  });
  if (alpha) panel.cursor("ew-resize").onDrag(ui.action("slideOpacity"));
  else panel.cursor("OperationNotAllowed").onPress(ui.action("slideOpacity"));
  return ui.fixed(sliderWidth, height, panel);
}

export default source({
  name: "Color",
  output: "color",
  value: [0, 0, 0],
  outputs: ({ config }) => ({ color: vector(config.alpha ? 4 : 3) }),
  holds: channels,
  config: { alpha: false, opacity: 1 },
  validate: { alpha: boolean(), opacity: n => Number.isFinite(n) && n >= 0 && n <= 1 },
  read({ config }) {
    return config.alpha ? [...config.color, config.opacity] : config.color;
  },
  actions: {
    slideOpacity({ config, x }) {
      if (!config.alpha) return {};
      return { opacity: clamp((x * sliderWidth - end) / travel) };
    },
  },
  display({ config }) {
    return [
      ui.ports(ui.colorEditor("color", {
        channels: false, source: ui.output("color"), alpha: { enabled: "alpha", opacity: "opacity" },
      }), { output: "color" }),
      ui.row([alphaSwitch(config.alpha), opacitySlider(config)], { gap }),
    ];
  },
  description: "RGB color source with optional alpha",
  tags: ["rgb", "alpha", "picker"],
  icon: `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18">
    <circle cx="5.5" cy="12.5" r="4.5" fill="#ff766e"/>
    <circle cx="13.5" cy="12.5" r="4.5" fill="#66c6ff"/>
    <circle cx="9.5" cy="5.5" r="4.5" fill="#ffca69"/>
  </svg>`,
  accent: "#ff927d",
});
