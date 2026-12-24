import { array, color, instruments, mustMatch, number, role, ui, variadic } from "@gemma/core";

const { max, min } = Math, places = names => names.filter(name => /^in\d+$/.test(name));
const carriesAlpha = shape => (shape.tuple ?? shape).length === 4 || !!shape.union?.some(carriesAlpha);
const seeThrough = ({ shapes, connected }) => places(connected).some(name => carriesAlpha(shapes[name]));

function sharesOf(values, names, weights, wired) {
  if (wired) mustMatch(["Weights", "Color"], weights, names);
  const given = names.map((name, i) => values[name] === null ? null : wired ? weights[i] : weights[name] ?? 1);
  const known = given.map(n => n === null ? null : max(0, min(1e300, n))), total = known.reduce((sum, n) => sum + n, 0);
  const even = 1 / known.filter(n => n !== null).length;
  return known.map(n => n === null ? null : total ? n / total : even);
}

export default {
  name: "Mix",
  config: { weights: {} },
  validate: { weights: weights => Object.values(weights).every(n => Number.isFinite(n) && n >= 0) },
  inputs: { in: variadic(color()), weights: role("optional", array(number())) },
  outputs: context => places(Object.keys(context.shapes)).length ? { mean: color(seeThrough(context) ? 4 : 3) } : {},
  labels: { inputs: { in: "Color" }, outputs: { mean: "Mixed" } },
  execute(context) {
    const { inputs, config } = context, names = places(Object.keys(inputs)), wired = context.connected.includes("weights");
    if (wired && inputs.weights === null) return null;
    const shares = sharesOf(inputs, names, wired ? inputs.weights : config.weights, wired);
    if (shares.every(share => share === null)) return null;
    const sum = [0, 0, 0, 0];
    shares.forEach((share, i) => {
      if (!share) return;
      const value = inputs[names[i]], part = share * (value[3] ?? 1);
      for (let k = 0; k < 3; k++) sum[k] += value[k] * part;
      sum[3] += part;
    });
    const [r, g, b, alpha] = sum;
    if (!seeThrough(context)) return { mean: [r, g, b] };
    return { mean: [...[r, g, b].map(n => alpha && n / alpha), alpha] };
  },
  actions: {
    fade({ start: { weights }, inputs, data: name, dx, shift }) {
      const names = places(Object.keys(inputs)), shares = sharesOf(inputs, names, weights), at = names.indexOf(name);
      if (!dx || shares[at] === null) return {};
      const share = instruments.slideFader(shares[at], { dx, shift }), rest = 1 - shares[at], others = shares.filter(n => n !== null).length - 1;
      return { weights: Object.fromEntries(names.map((other, i) => [other, shares[i] === null ? weights[other] ?? 1
        : i === at ? share : (1 - share) * (rest ? shares[i] / rest : 1 / others)])) };
    },
  },
  display(context) {
    const { ports, output, config } = context, names = places(Object.keys(ports)), { connected: wired, value: weights } = ports.weights;
    const colors = Object.fromEntries(names.map(name => [name, ports[name].value]));
    const fits = !wired || weights?.length === names.length, shares = fits ? sharesOf(colors, names, wired ? weights : config.weights, wired) : [];
    const { mint, amber, formatNumber, colorHex } = instruments, known = shares.filter(share => share != null).length;
    const rows = names.map((name, i) => {
      const share = shares[i] ?? undefined, { text, unit } = formatNumber("percentage", share ?? 0, { places: 0 });
      return ui.ports(instruments.fader({
        at: share, text: text + " " + unit, color: wired ? mint : amber, off: !share, mark: known && 1 / known,
        meter({ draw }, { x, w, meter }) {
          draw.rect(x, meter - 3, w, 6, { radius: 3, fill: colorHex(colors[name]) ?? "#2b3d41" });
        },
        drag: !wired && known > 1 && share !== undefined ? ui.action("fade", name) : undefined,
      }), { input: name });
    });
    return [
      ui.column([...rows, ui.ports(instruments.fader({}), { input: "in" })], { gap: "joined" }),
      ui.ports(instruments.colorLamp(names.length ? output("mean") : null, { width: 264 }), { input: "weights", ...(names.length && { output: "mean" }) }),
    ];
  },
  description: "Mix colors by their weights",
  tags: ["average", "blend", "weights", "vector", "color", "alpha", "rgba"],
  icon: `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" fill="currentColor">
    <path d="M1.8 3h14.4M1.8 9h14.4M1.8 15h14.4" stroke="currentColor" stroke-width="1.6" stroke-linecap="round"/>
    <circle cx="5" cy="3" r="2.5"/>
    <circle cx="13" cy="9" r="2.5"/>
    <circle cx="7" cy="15" r="2.5"/>
  </svg>`,
  accent: "#bf9bff",
};
