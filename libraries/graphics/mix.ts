import { array, color, gp, input, instruments, node, number, output, ui, type Color, type Gradient, type Kind, type Shadow, type Table, type Vector3, type Vector4, setting, any, optional, typeOf } from "@gemma/core";
import { kindsOf, mustMatch } from "@gemma/core/internal.ts";
import { colorOf, seeThrough } from "./stops.ts";

const { max, min } = Math;
const width = 264, height = 66, x = width / 2, y = height / 2, h = y - 3, w = x - 2, ear = 17;

function sharesOf(colors: readonly (Color | null | undefined)[], names: readonly string[], weights: Table<number>, wired?: readonly (number | null)[] | null) {
  if (wired) mustMatch(["Weights", "Color"], wired, colors);
  const given = colors.map((color, i) => !color ? null : wired ? wired[i] : weights[names[i]] ?? 1);
  const known = given.map(n => n === null ? null : max(0, min(1e300, n))), total = known.reduce<number>((sum, n) => sum + (n ?? 0), 0);
  const even = 1 / known.filter(n => n !== null).length;
  return known.map(n => n === null ? null : total ? n / total : even);
}

function isClear() {
  const kinds = Object.values(typeOf("color") ?? {}).map(kindsOf), all = (kinds: readonly Kind[], count: number) => kinds.every(({ length }) => length === count);
  return kinds.some(kinds => all(kinds, 4)) || (kinds.every(kinds => all(kinds, 3)) ? false : undefined);
}

function lamp(value: unknown) {
  const { colorHex, low, tint } = instruments, { linear } = gp, color = colorHex(value);
  return ui.fixed(width, height, instruments.face(width, height, p => {
    const { draw, line } = p;
    const ring = (inset: number, fill: string | Gradient, shadow?: Shadow, ends = ear, lift = 0) => draw.rect(x - w + ends + inset, y - h + inset - lift,
      2 * (w - ends - inset), 2 * (h - inset), { radius: 13 - inset, fill, ...(shadow ? { shadow } : {}) });
    const glow = color ? max(...[1, 3, 5].map(i => parseInt(color.slice(i, i + 2), 16))) / 255 : 0;
    ring(0, "#20272a", p.cast(1.6), 0);
    ring(0.7, linear("#fbfcf9", "#7c888c"), undefined, 0);
    for (const side of [-1, 1]) p.screw(x + side * (w - 11.5), y, 5);
    ring(5, linear("#4d585c", "#e4e9e8"));
    ring(6.2, "#07090a");
    ring(7.4, color ? tint(color, -0.22) : linear("#1c2729", "#465757"), glow ? { blur: 8 * glow, color: color + "b0" } : undefined);
    if (!color) return line(x - 9, y, x + 9, y, low, 2);
    ring(8.5, color, undefined, ear, 1);
    draw.rect(x - w + 34, y - h + 12, 2 * w - 68, 4, { radius: 2, fill: "#ffffff40" });
  }));
}

export default node({
  name: "Mix",
  types: {} as { data: { fade: number } },
  settings: {
    faders: setting(any() as Kind<Table<number>>, {}, "", { check(weights) { if (!Object.values(weights).every(n => n >= 0 && n < Infinity)) throw "Every weight is at least 0"; } }),
  },
  inputs: {
    color: () => input(optional(color()), null, "A color to mix in."),
    weights: input(optional(array(number())), null, "How much of each color goes in, instead of the faders."),
  },
  outputs() {
    const clear = isClear();
    return { mixed: output(clear === undefined ? color() : colorOf(clear), "The mixed color.") };
  },
  execute({ color, weights, faders }) {
    const colors = Object.values(color);
    if (weights === null) return null;
    const shares = sharesOf(colors, Object.keys(color), faders, weights);
    if (shares.every(share => share === null)) return null;
    const sum = [0, 0, 0, 0];
    shares.forEach((share, i) => {
      const value = colors[i];
      if (!share || !value) return;
      const [r, g, b, a = 1] = value, part = share * a;
      [r, g, b, 1].forEach((n, k) => sum[k] += n * part);
    });
    const [r, g, b, alpha] = sum, whole = alpha || 1;
    const mixed: Vector3 | Vector4 = isClear() ?? seeThrough(colors) ? [r / whole, g / whole, b / whole, alpha] : [r, g, b];
    return { mixed };
  },
  actions: {
    fade({ start, names: { color: names }, data: at, dx, moved }) {
      const weights = start.faders, shares = sharesOf(Object.values(start.color), names, weights), held = shares[at];
      if (!dx || held === null) return {};
      const share = moved(held, dx, 1 / instruments.faderTravel, { min: 0, max: 1 }), rest = 1 - held, others = shares.filter(n => n !== null).length - 1;
      return { faders: Object.fromEntries(shares.map((old, i) => [names[i], old === null ? weights[names[i]] ?? 1
        : i === at ? share : (1 - share) * (rest ? old / rest : 1 / others)])) };
    },
  },
  display(context) {
    const { ports, outputs, config } = context, names = ports.color.map(({ name }) => name), { connected: wired, value: weights } = ports.weights;
    const colors = ports.color.map(({ value }) => value);
    const fits = !wired || weights?.length === names.length, shares = fits ? sharesOf(colors, names, config.faders, weights) : [];
    const { numberText, colorHex } = instruments, known = shares.filter(share => share != null).length;
    const rows = names.map((name, i) => {
      const share = shares[i] ?? undefined;
      return ui.ports(instruments.fader({
        at: share, text: numberText(share ?? 0, { format: "percentage", places: 0 }), live: wired, off: !share, mark: known && 1 / known,
        meter({ draw }, { x, w, meter }) {
          draw.rect(x, meter - 3, w, 6, { radius: 3, fill: colorHex(colors[i]) ?? "#2b3d41" });
        },
        drag: known > 1 && share !== undefined ? ui.action("fade", i) : undefined,
      }), { input: name });
    });
    return [
      ui.column([...rows, ui.ports(instruments.fader({}), { input: "color" })], { gap: "joined" }),
      ui.ports(lamp(names.length ? outputs.mixed : null), { input: "weights", ...names.length ? { output: "mixed" } : {} }),
    ];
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
