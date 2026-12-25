import { choice, input, number, output, texture, ui } from "@gemma/core";
import { monitors } from "./monitor.js";
import { pass } from "./pass.js";
import { laid } from "./pixels.js";

const painted = name => `front.a * back.a * ${name}(front.rgb / max(front.a, 1e-5), back.rgb / max(back.a, 1e-5))`;
const blends = {
  Over: "f", Add: "f + b", Subtract: "max(b - f, vec3f(0))", Difference: "abs(f - b)",
  Multiply: "front.rgb * back.rgb",
  Screen: "f + b - min(front.rgb, vec3f(front.a)) * min(back.rgb, vec3f(back.a))",
  Overlay: painted("overlay"), Hue: painted("hue"),
  Darken: "min(f, b)", Lighten: "max(f, b)", "Soft Light": painted("softLight"), Color: painted("tint"),
  "Color Burn": painted("burn"), "Color Dodge": painted("dodge"), "Hard Light": painted("hardLight"), Luminosity: painted("luminosity"),
};
const modes = Object.keys(blends);
const code = mode => `${laid}
fn overlay(f: vec3f, b: vec3f) -> vec3f {
  let below = displayRGB(b);
  return linearRGB(below + (2 * displayRGB(f) - 1) * max(min(below, 1 - below), vec3f(0)));
}
fn hardLight(f: vec3f, b: vec3f) -> vec3f {
  let s = saturate(displayRGB(f));
  let d = displayRGB(b);
  return linearRGB(select(1 - 2 * (1 - s) * (1 - d), 2 * s * d, s <= vec3f(0.5)));
}
fn softLight(f: vec3f, b: vec3f) -> vec3f {
  let s = saturate(displayRGB(f));
  let d = displayRGB(b);
  let bright = select(sqrt(d), ((16 * d - 12) * d + 4) * d, d <= vec3f(0.25));
  return linearRGB(select(d + (2 * s - 1) * (bright - d), d - (1 - 2 * s) * d * (1 - d), s <= vec3f(0.5)));
}
fn dodge(f: vec3f, b: vec3f) -> vec3f {
  let d = displayRGB(b);
  return linearRGB(max(d, min(vec3f(1), d / max(1 - displayRGB(f), vec3f(1e-6)))));
}
fn burn(f: vec3f, b: vec3f) -> vec3f {
  let d = displayRGB(b);
  return linearRGB(select(1 - min(vec3f(1), (1 - d) / max(displayRGB(f), vec3f(1e-6))), d, d > vec3f(0.998)));
}
fn light(c: vec3f) -> f32 { return dot(c, vec3f(0.3, 0.59, 0.11)); }
fn vivid(c: vec3f) -> f32 { return max(c.r, max(c.g, c.b)) - min(c.r, min(c.g, c.b)); }
fn lit(c: vec3f, level: f32) -> vec3f {
  let away = c - light(c);
  let least = min(away.r, min(away.g, away.b));
  let most = max(away.r, max(away.g, away.b));
  let low = select(1.0, level / max(-least, 1e-6), level + least < 0);
  let high = select(1.0, max(0.0, 1 - level) / max(most, 1e-6), level + most > 1);
  return level + away * min(low, high);
}
fn strong(c: vec3f, amount: f32) -> vec3f {
  let range = vivid(c);
  return select((c - min(c.r, min(c.g, c.b))) * amount / max(range, 1e-6), vec3f(0), range < 1e-6);
}
fn hue(f: vec3f, b: vec3f) -> vec3f { let d = displayRGB(b); return linearRGB(lit(strong(displayRGB(f), vivid(d)), light(d))); }
fn tint(f: vec3f, b: vec3f) -> vec3f { return linearRGB(lit(displayRGB(f), light(displayRGB(b)))); }
fn luminosity(f: vec3f, b: vec3f) -> vec3f { return linearRGB(lit(displayRGB(b), light(displayRGB(f)))); }
fn draw(at: vec2f) -> vec4f {
  let front = laid(image0, at) * settings.opacity;
  let back = laid(image1, at);
  let f = front.rgb * back.a;
  let b = back.rgb * front.a;
  let mixed = ${blends[mode]};
  let apart = front.rgb * (1 - back.a) + back.rgb * (1 - front.a);
  return vec4f(apart + mixed, ${mode === "Add" ? "min(1, front.a + back.a)" : "front.a + back.a - front.a * back.a"});
}`;

export default {
  name: "Composite", accent: "#ff9ec4",
  description: "Lay one picture over another",
  tags: ["over", "merge", "blend", "layer", "add", "multiply", "opacity", "fade", "overlay", "screen", "subtract", "difference", "lighten", "darken", "soft light", "hard light", "color dodge", "color burn", "hue", "color", "luminosity", "tint", "blend mode", "picture"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round">
    <path d="M6 5.6V2h10.2v9h-3.6"/>
    <rect x="1.8" y="5.6" width="10.8" height="10.4" rx="1" fill="currentColor" fill-opacity="0.35"/>
  </svg>`,
  inputs: {
    foreground: input(texture(), null, "The picture on top."),
    background: input(texture(), null, "The picture below, which sets the size."),
    opacity: input(number(), 1, "How strongly the top picture shows, from 0 to 1."),
  },
  config: { mode: "Over" },
  validate: { mode: choice(...modes) },
  outputs: { image: output(texture(), "Both pictures in one.") },
  execute({ inputs: { foreground, background, opacity }, config: { mode } }) {
    if (foreground === null) return { image: background };
    if (opacity === null) return null;
    const { width, height } = (background ?? foreground).texture;
    return { image: pass({ width, height, images: [foreground, background], code: code(mode),
      settings: { size: [width, height], opacity: Math.max(0, Math.min(1, opacity)) } }) };
  },
  display(context) {
    const { foreground, background } = context.ports;
    return [
      monitors(context, { foreground: foreground.value, background: background.value }, 251),
      ui.number("opacity", { format: "percentage", min: 0, max: 1, span: [0, 1] }),
      ui.select("mode", { options: modes }),
    ];
  },
};
