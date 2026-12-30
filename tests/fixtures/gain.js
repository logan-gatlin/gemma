import { gp } from "@gemma/core";
import { field, plate } from "@gemma/ui";

export default class {
  static meta = { name: "Metered Gain" };
  signal = 4;
  gain = 1;
  static test = 'fields signal:number gain:number; in signal gain; out result:number';
  execute(rows) { return rows.map(({ signal, gain }) => ({ result: signal * gain })); }
  display({ gain }) {
    return plate(field("signal"), gp.canvas(({ draw, width, height }) => {
      draw.rect(0, 0, width, height, { radius: 5, fill: "#171b22" });
      draw.rect(0, 0, width * Math.min(1, gain / 2), height, { radius: 5, fill: "#61e3c2" });
    }, { width: 212, height: 28 }).ports({ input: "gain" }), field(">result"),
    gp.text("Reset gain").onPress(({ shift }) => ({ gain: shift ? 0 : 1 })));
  }
}
