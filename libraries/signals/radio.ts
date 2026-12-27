import { gp } from "@gemma/core";
import { channelPress } from "@gemma/core/internal.ts";
import { canvas, plate } from "@gemma/ui";

export function radio(way: "transmits" | "receives", value: unknown) {
  const shown = typeof value === "string" ? value.replace(/^<svg/, "\u200b<svg") : value;
  const pane = canvas(188, 44, p => {
    p.rect(0, 0, 188, 44, "glass");
    p.show(shown, 10, 7, 168, 30, { size: 19, color: "cable" });
  });
  const sign = gp.div().size(188, 34).cursor("pointer").onPress(channelPress(way));
  return plate(pane.ports(way === "transmits" ? { input: "value" } : { output: "value" }), sign);
}
