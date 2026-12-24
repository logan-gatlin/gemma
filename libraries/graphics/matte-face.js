import { instruments, mediaError, ui } from "@gemma/core";
import { absent, progress } from "./matte.js";
import { megabytes } from "./matte-sources.js";

const { amber, ivory, low, mint, picturePanel } = instruments, wide = 266, small = { width: 64, height: 48 }, gap = 7;
const keepDrawing = () => performance.now();

function counted({ stage, done, total }) {
  if (stage === "Downloading") return `${Math.floor(done)} of ${Math.round(total)} MB`;
  return total ? `${done + 1} of ${total}` : "";
}

const gauge = (width, state, done) => ui.fixed(width, small.height, instruments.face(width, small.height, p => {
  const bar = width - 16, share = state?.total ? Math.min(1, state.done / state.total) : 0;
  p.well(0, 0, width, small.height);
  if (!state) return p.text(width / 2, small.height / 2 + 4.5, done ? "DONE" : "—", done ? mint : low, 12.5);
  p.draw.text(8, 16, state.stage, { color: amber, size: 11.5, maxWidth: bar });
  p.draw.rect(8, 22, bar, 6, { fill: "#30464a", radius: 2 });
  if (share > 0) p.draw.rect(8, 22, Math.max(3, bar * share), 6, { fill: amber, radius: 2 });
  p.draw.text(width - 8, 41, counted(state), { color: ivory, size: 11.5, align: "end", maxWidth: bar });
}));

const strands = [[10, -3, 50], [14, 2, 72], [18, -4, 58], [23, 3, 76], [27, -2, 46], [31, 4, 70], [36, -3, 62], [40, 4, 74], [44, 2, 44]];

function hair(from, y, bend, length, reach) {
  let path = `M${from - 2} ${y}`;
  for (let x = 0; x < Math.min(length, reach);) {
    x = Math.min(x + 6, length, reach);
    path += `L${from + x} ${y + bend * Math.sin(2.2 * x / length)}`;
  }
  return path;
}

const band = context => instruments.numberFace(context, "edge", { width: wide, height: 54, min: 0, max: 400, step: 1, unit: "%", inlineEntry: true }, (p, { value, color, entry }) => {
  const left = 5, right = 160, high = p.height - 10, edge = (left + right) / 2, reach = Math.min(4, Math.max(0, value / 100)) * 18;
  p.well(0, 0, p.width, p.height);
  p.draw.rect(left, 5, edge - left, high, { fill: "#d9d2bd" });
  if (reach) {
    p.path(strands.map(([y, bend, length]) => hair(edge, y, bend, length, reach)).join(""), "#d9d2bd", 1.5);
    p.draw.rect(edge - reach, 5, 2 * reach, high, { fill: "#ffb45c40" });
  }
  for (const side of reach ? [-1, 1] : [1]) p.line(edge + side * reach, 6, edge + side * reach, 4 + high, color, 2);
  p.text(p.width - 10, 20, "Edge width", low, 11, "end");
  p.number(value, { x: right + 12, y: 36, width: p.width - right - 22, size: 16, slots: 1, compact: true, color, unit: "%", entry });
});

export function face(context) {
  const { ports: { image, mask: rough }, config, busy, output } = context;
  const picture = output("image"), files = picture ? [] : absent(!!rough, config.edge), size = `Download ${Math.round(megabytes(files))} MB`;
  const unplugged = !image.connected ? "No image" : rough && !rough.connected ? "No mask" : null, ready = image.value && rough?.value !== null;
  let fault = [image, rough].map(port => port?.value && mediaError(port.value)).find(Boolean), state;
  const running = busy && !unplugged && !fault, idle = ready && !running && !picture;
  if (image.value && !fault && (running || idle)) state = progress(image.value, !!rough, config);
  if (idle) fault ??= state?.failed;
  if (running) {
    keepDrawing();
    state ??= { stage: "Starting" };
  }
  const note = unplugged ?? (running ? "Working" : !ready ? "Waiting for input" : files.length ? "Download once, then it works offline" : "Ready");
  const narrow = wide - (rough ? 2 : 1) * (small.width + gap);
  return [
    ui.column([
      ui.ports(picturePanel(picture, note, fault && { fault }), { input: "image", output: "image" }),
      ui.ports(ui.row([
        ...rough ? [picturePanel(rough.value, "—", small)] : [],
        gauge(narrow, running && state, !!picture),
        picturePanel(output("mask"), "—", small),
      ], { gap }), { ...rough && { input: "mask" }, output: "mask" }),
    ], { gap }),
    band(context),
    instruments.springKeys([[ui.increment("start"), !running && files.length ? size : fault ? "Try again" : "Start", !idle]], { width: wide }),
  ];
}
