import { any, array, color, input, number, optional, output, setting, typeOf, type Color, type Kind, type Table, type Vector4 } from "@gemma/core";
import { loose, mustMatch, node } from "@gemma/core/internal.ts";
import { canvas, column, moved, plate, screen } from "@gemma/ui";
import { boundedColor, tint } from "./stops.ts";

const { max, min } = Math;
const width = 292, left = 76, span = 132, percent = number({ min: 0, max: 1, unit: "%" });

function sharesOf(colors: readonly (Color | null | undefined)[], names: readonly string[], weights: Table<number>, wired?: readonly (number | null)[] | null) {
  if (wired) mustMatch(["Weights", "Color"], wired, colors);
  const shares = new Array<number | null>(colors.length);
  let total = 0, count = 0;
  for (let i = 0; i < colors.length; i++) {
    const n = !colors[i] ? null : wired ? wired[i] : weights[names[i]] ?? 1;
    const share = shares[i] = n === null ? null : max(0, min(1e300, n));
    if (share !== null) {
      total += share;
      count++;
    }
  }
  for (let i = 0; i < shares.length; i++) {
    const n = shares[i];
    if (n !== null) shares[i] = total ? n / total : 1 / count;
  }
  return shares;
}

export default node({
  whole: "each",
  name: "Mix",
  settings: {
    faders: setting(any() as Kind<Table<number>>, {}, "", { check(weights) { if (!Object.values(weights).every(n => n >= 0 && n < Infinity)) throw "Every weight is at least 0"; } }),
  },
  inputs: {
    color: () => input(optional(color()), null, "A color to mix in."),
    weights: input(optional(array(number())), null, "How much of each color goes in, instead of the faders."),
  },
  outputs: { mixed: output(color(), "The mixed color.") },
  execute({ color, weights, faders }) {
    const colors = Object.values(color);
    if (weights === null) return null;
    const shares = sharesOf(colors, Object.keys(color), faders, weights);
    if (shares.every(share => share === null)) return null;
    let r = 0, g = 0, b = 0, alpha = 0;
    for (let i = 0; i < shares.length; i++) {
      const share = shares[i], value = colors[i];
      if (!share || !value) continue;
      const color = boundedColor(value), part = share * color[3];
      r += color[0] * part;
      g += color[1] * part;
      b += color[2] * part;
      alpha += part;
    }
    const whole = alpha || 1;
    const mixed: Vector4 = [r / whole, g / whole, b / whole, alpha];
    return { mixed };
  },
  display({ color, faders, weights }, { mixed }) {
    const names = Object.keys(color), colors = Object.values(color), wired = !!typeOf("weights");
    const shares = !wired || weights?.length === names.length ? sharesOf(colors, names, faders, weights) : [];
    const known = shares.filter(share => share != null).length;
    const rows = names.map((name, i) => canvas(width, 42, p => {
      const share = shares[i], local = !typeOf(name), editable = known > 1 && !wired;
      p.rect(0, 0, width, 42, "glass");
      p.show(colors[i], 6, 5, local ? 32 : 54, 32, { type: name });
      if (local) p.show("×", 40, 7, 22, 28, { fill: "key", onPress: { [name]: undefined } });
      p.rect(left - 2, 15, span + 4, 6, { fill: "hole", radius: 3 });
      if (share == null) return;
      const change = (part: number) => Object.fromEntries(shares.map((old, k) => [names[k], old === null ? faders[names[k]] ?? 1
        : k === i ? part : (1 - part) * (share < 1 ? old / (1 - share) : 1 / (known - 1))]));
      const at = left + span * share, equal = 1 / known;
      p.path(`M${left + span * equal} 26v7`, { stroke: "quiet", width: 1.5 });
      const free = known > 1 ? loose("weights") : 0;
      if (editable) {
        const limits = { min: 0, max: 1, stops: [equal] };
        p.rect(left - 12, 0, span + 24, 42, { cursor: "ew-resize", onDrag: { faders: ({ from, dx }) => change(moved(0, from.x - left + dx, 1 / span, limits)) } });
        p.rect(at - 9, 0, 18, 42, { cursor: "ew-resize", onDrag: { faders: ({ dx }) => dx ? change(moved(share, dx, 1 / span, limits)) : faders } });
      }
      if (free < 1) p.path([[left, 18], [at, 18]], { stroke: "cable", width: 3, opacity: 1 - free });
      if (free) {
        p.rect(at - 9, 4, 18, 28, { fill: "handle", radius: 4, opacity: free });
        p.path(`M${at} 9v18`, { stroke: "bright", width: 2, opacity: free });
      }
      p.show(share, 222, 6, 64, 30, editable ? { id: name, type: percent, onPress: { faders: ({ value }) => change(value) } } : { unit: "%", color: "cable" });
    }).ports({ input: name }));
    const add = canvas(width, 30, p => p.show("+", 0, 0, width, 30, { fill: "key", size: 20, onPress: { color: tint(names.length) } }));
    return plate(column(...rows, add.ports({ input: "color" })), screen(mixed, { width, height: 62 }).ports({ input: "weights", output: "mixed" }));
  },
  description: "Mix colors by their weights",
  tags: ["blend", "weights", "average", "vector", "color", "alpha", "rgba", "halfway"],
  icon: `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" fill="currentColor">
    <path d="M1.8 3h14.4M1.8 9h14.4M1.8 15h14.4" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"/>
    <circle cx="5" cy="3" r="2.5"/>
    <circle cx="13" cy="9" r="2.5"/>
    <circle cx="7" cy="15" r="2.5"/>
  </svg>`,
  accent: "#bf9bff",
});
