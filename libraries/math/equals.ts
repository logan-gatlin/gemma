import { boolean, equalValues, gp, input, instruments, node, one, output, ui, type Vector4 } from "@gemma/core";

const width = 100, height = 72, y = height / 2, a = y - instruments.jack / 2, b = y + instruments.jack / 2;
const bars: readonly Vector4[] = [[-6.6, -3.6, 6.6, -3.6], [-6.6, 3.6, 6.6, 3.6]], struck: readonly Vector4[] = [...bars, [-3.8, 7.8, 3.8, -7.8]];

const lamps = (result: boolean | null) => instruments.face(width, height, p => {
  const { draw, path } = p, { linear } = gp, { mint, tint } = instruments;
  path(`M0 ${a}H9V${b}H0M9 ${y}H20`, "#5d686b", 1.8);
  draw.rect(20, y - 23, 79, 46, { radius: 11, fill: "#0a0d0e", shadow: p.cast(1.8) });
  draw.rect(20.8, y - 22.2, 77.4, 44.2, { radius: 10.2, fill: linear("#66727680", "#0a0d0e00") });
  draw.rect(22.2, y - 20.8, 74.6, 41.4, { radius: 8.8, fill: linear("#343e42", "#1a2123") });
  let hoods = "", rims = "";
  for (const [x, lit, color, sign] of [[40.5, result === true, mint, bars], [78.5, result === false, "#ff7a5e", struck]] as const) {
    draw.circle(x, y + 1.5, 15.4, { fill: "#07090a" });
    draw.circle(x, y + 1.5, 14.2, { fill: lit ? linear(tint(color, -0.84), tint(color, -0.62)) : linear("#0c1315", "#27333580"),
      ...instruments.glow(String(x), lit, color, 5, 0.56) });
    const mark = sign.map(([a, b, c, d]) => `M${x + a} ${y + 2.6 + b}L${x + c} ${y + 2.6 + d}`).join("");
    if (lit) path(mark, color + "4a", 6.2);
    path(mark, lit ? tint(color, 0.18) : "#4b5a5e", 3);
    const rim = `M${x - 16.6} ${y + 1.5}A16.6 16.6 0 0 1 ${x + 16.6} ${y + 1.5}`;
    hoods += `${rim}A17.2 17.2 0 0 0 ${x - 16.6} ${y + 1.5}Z`;
    rims += rim;
  }
  path(hoods, "#0a0d0e", 1.4, "#0a0d0e");
  path(rims, "#7f8d92", 1.2);
});

export default node({
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round">
    <path d="M3 6h12M3 12h12"/>
  </svg>`,
  accent: "#c5acff",
  name: "Equals", description: "Test whether two values match",
  tags: ["equal", "compare", "condition", "empty", "has value", "choice", "same", "exactly", "identical"],
  inputs: {
    a: input(one(), null, "The first value."),
    b: input(one(), null, "The value that should match it."),
  },
  outputs: { result: output(boolean(), "Whether both are the same.") },
  execute: ({ inputs: { a, b } }) => ({ result: equalValues(a, b) }),
  display: context => [instruments.mount(ui.fixed(width, height, lamps(context.outputs.result)), { a, b }, { result: y })],
});
