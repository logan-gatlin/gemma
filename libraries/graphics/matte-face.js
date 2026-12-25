import { gp, instruments, mediaError, ui } from "@gemma/core";
import { absent, widest } from "./matte.js";
import { megabytes } from "./onnx-files.js";

const { amber, ivory, mint, picturePanel, travel } = instruments, wide = 266, small = { width: 64, height: 48 }, gap = 7;

function counted({ stage, done, total }) {
  if (stage === "Downloading") return `${Math.floor(done)} of ${Math.round(total)} MB`;
  return total ? `${done} of ${total}` : "";
}

const gauge = (width, state, done) => instruments.screen(small.height, p => {
  const bar = width - 16, color = state ? amber : mint;
  const share = travel("share", state ? Math.min(1, state.done / state.total || 0) : done ? 1 : 0);
  p.draw.text(8, 16, state ? state.stage : done ? "Done" : "", { color, size: 11.5, maxWidth: bar });
  p.draw.rect(8, 22, bar, 6, { fill: "#30464a", radius: 2 });
  if (share > 0) p.draw.rect(8, 22, Math.max(3, bar * share), 6, { fill: color, radius: 2 });
  if (state) p.draw.text(width - 8, 41, counted(state), { color: ivory, size: 11.5, align: "end", maxWidth: bar });
}, width);

const strands = [[10, -3, 50], [14, 2, 72], [18, -4, 58], [23, 3, 76], [27, -2, 46], [31, 4, 70], [36, -3, 62], [40, 4, 74], [44, 2, 44]];

function hair(from, y, bend, length, reach) {
  let path = `M${from - 2} ${y}`;
  for (let x = 0; x < Math.min(length, reach);) {
    x = Math.min(x + 6, length, reach);
    path += `L${from + x} ${y + bend * Math.sin(2.2 * x / length)}`;
  }
  return path;
}

const band = ui.number("edgeWidth", { format: "percentage", min: 0, max: widest, width: wide, height: 54, inset: 160, sign(p, { value, color }) {
  const left = 5, right = 160, high = p.height - 10, edge = (left + right) / 2, reach = travel("edge", 72 * Math.min(1, Math.max(0, value) / widest));
  p.draw.rect(left, 5, edge - left, high, { fill: gp.fade(color, 0.3) });
  if (reach) {
    p.path(strands.map(([y, bend, length]) => hair(edge, y, bend, length, reach)).join(""), gp.fade(color, 0.6), 1.5);
    p.draw.rect(edge - reach, 5, 2 * reach, high, { fill: gp.fade(instruments.amber, 0.25) });
  }
  for (const side of reach ? [-1, 1] : [1]) p.line(edge + side * reach, 6, edge + side * reach, 4 + high, color, 2);
} });

export function face(context, models) {
  const { ports, busy, report, error, output } = context, { image, mask: rough } = ports;
  const picture = output("image"), missing = ["image", ...rough.connected ? ["mask"] : [], "edgeWidth"].some(key => instruments.sample(context, key) == null);
  const damaged = [image, rough].map(({ value }) => value && mediaError(value)).find(Boolean);
  const running = busy && !missing && !damaged, idle = !missing && !damaged && !running && !picture;
  const files = idle ? absent(models, rough.connected, instruments.sample(context, "edgeWidth")) : [], failed = idle && error;
  const note = files.length ? "Download once, then it works offline" : "—";
  const label = failed ? "Try again" : files.length ? `Download ${Math.round(megabytes(files))} MB` : "Start";
  const narrow = wide - (rough.connected ? 2 : 1) * (small.width + gap);
  return [
    ui.column([
      ui.ports(picturePanel(picture, { note, fault: damaged ?? (failed || undefined) }), { input: "image", output: "image" }),
      ui.ports(ui.row([
        ...rough.connected ? [picturePanel(rough.value, { ...small, fault: null })] : [],
        idle ? instruments.springKeys([[ui.again(), label]], { width: narrow, height: small.height })
          : gauge(narrow, running && (report ?? { stage: "Starting" }), !!picture),
        picturePanel(output("mask"), { ...small, fault: null }),
      ], { gap }), { input: "mask", output: "mask" }),
    ], { gap }),
    band,
  ];
}
