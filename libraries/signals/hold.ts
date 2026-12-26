import { any, boolean, gp, input, instruments, node, output, ui, type Port, union, array, typeOf } from "@gemma/core";

const width = 212, height = 128, feed = 17, valve = feed + instruments.jack, kept = 108, middle = width / 2, bore = 25;

interface Valve { readonly ports: { readonly value: Port }; readonly outputs: { readonly value: unknown } }
function pipe(context: Valve, open: boolean, driven: boolean) {
  const { amber, mint } = instruments, { value } = context.ports, wired = value.connected, live = open && wired;
  const turn = instruments.travel("valve", open ? 1 : 0) * 0.47 * Math.PI, [across, up] = [Math.cos(turn) * bore, Math.sin(turn) * bore];
  return instruments.face(width, height, p => {
    const { draw, line, path } = p, { linear } = gp, idle = "#3d4c50";
    draw.rect(middle - bore - 5, 30, 2 * bore + 10, 62, { fill: linear("#5d696d", "#c9d1d2", 90) });
    draw.rect(middle - bore, 30, 2 * bore, 62, { fill: linear("#101a1d", "#22363b", 90) });
    for (const x of [middle - 13, middle + 13]) {
      const gap = live ? 0 : 8;
      line(x, 38, x, valve - gap, wired ? mint : idle, 2);
      line(x, valve + gap, x, 80, live ? mint : idle, 2);
      path(`M${x - 5} 75l5 6l5 -6`, live ? mint : idle, 2);
    }
    p.rod(middle - across, valve + up, middle + across, valve - up, 8);
    if (driven) p.bead(middle, valve, 6.5, true, mint);
    else p.disc(middle, valve, 6.5, "brass");
    p.well(0, 0, width, 2 * feed);
    p.value(value.value, { x: 12, y: feed, width: width - 24, size: 18, shape: value.shape });
    p.well(0, height - 40, width, 40);
    p.value(context.outputs.value, { x: 12, y: kept, width: width - 24, size: 26, height: 28, color: live ? mint : amber, shape: value.shape });
  });
}

export default node({
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M6 3H2v4m10-4h4v4M2 11v4h4m10-4v4h-4M7 7v4m4-4v4"/>
  </svg>`,
  accent: "#61e3c2",
  name: "Hold", description: "Let a value through while Open is on, and keep the last one otherwise",
  tags: ["capture", "latch", "sample", "freeze", "pause"],
  remembers: true,
  inputs: {
    value: input(union(any(), array(any())), null, "The value to follow and keep."),
    open: input(boolean(), false, "Follows the value while this is on, and keeps the last one while it is off."),
  },
  outputs: () => ({ value: output(typeOf("value"), "The live value while open, else the last one.") }),
  execute: ({ inputs: { value, open }, previous }) => ({ value: open ? value : previous?.outputs.value ?? null }),
  display(context) {
    const driven = context.ports.open.connected, face = pipe(context, instruments.sample(context, "open") === true, driven);
    face.onPress(!driven && ui.flip("open"));
    return [instruments.mount(ui.fixed(width, height, face), { value: feed, open: valve }, { value: kept })];
  },
});
