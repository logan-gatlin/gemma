import { boolean, gp, input, instruments, number, ui } from "@gemma/core";

export const settings = { fromLow: 0, fromHigh: 1, clamp: false, legacy: false };
export const applies = config => Object.keys(settings).some(key => config[key] !== settings[key]);

export const inputs = config => ({
  fromLow: input(number(), config.fromLow),
  fromHigh: input(number(), config.fromHigh),
  clamp: input(boolean(), config.clamp),
});

export function remap({ value, fromLow, fromHigh, toLow, toHigh, clamp }) {
  if ([value, fromLow, fromHigh, toLow, toHigh, clamp].includes(null)) return { value: null };
  if (fromLow === fromHigh) return { value: null, fault: "From has no width" };
  let part = (value - fromLow) / (fromHigh - fromLow);
  if (clamp) part = Math.max(0, Math.min(1, part));
  const result = part === 1 ? toHigh : toLow + (toHigh - toLow) * part;
  if (!Number.isFinite(fromHigh - fromLow) || !Number.isFinite(result)) return { value: null, fault: "Too large" };
  return { value: result === 0 ? 0 : result, part };
}

const names = ["value", "fromLow", "fromHigh", "toLow", "toHigh", "clamp"];

export function display(context) {
  const now = Object.fromEntries(names.map(name => [name, instruments.sample(context, name) ?? null]));
  return [
    slideRule({ ...remap(now), value: now.value, result: context.output("value"), clamp: now.clamp }),
    instruments.numberRows(context, [
      ["fromLow", "From low"], ["fromHigh", "From high"], ["toLow", "To low"], ["toHigh", "To high"],
    ]),
    ui.ports(instruments.switchRow("clamp", now.clamp, "Clamp", { driven: context.ports.clamp.connected }), { input: "clamp" }),
  ];
}

function slideRule({ value, part, result, fault, clamp }, { width = 232 } = {}) {
  const { face, ink, mint, low } = instruments;
  const line = 15, top = 36, tall = 66, height = 138, left = 46, right = width - left, lane = top + tall / 2;
  const body = face(width, height, p => {
    const { draw, path, text } = p, { linear } = gp, bottom = top + tall;
    const figure = { x: 44, width: width - 56, size: 18, digits: 10, color: mint };
    for (const [y, name] of [[line, "In"], [height - line, "Out"]]) {
      p.well(0, y - line, width, 2 * line);
      text(12, y + 4.5, name, low, 12, "start");
    }
    p.number(value, { ...figure, y: line });
    if (fault) text(width - 12, height - line + 5, fault, low, 13.5, "end", width - 56);
    else p.number(result, { ...figure, y: height - line });

    p.opening(0, top, width, tall);
    draw.rect(1, top + 1, width - 2, tall - 2, { radius: 3, fill: linear("#f7f3e4", "#ebe6d2") });
    draw.rect(1, top + 1, left - 1, tall - 2, { fill: "#8a7f6b2e" });
    draw.rect(right, top + 1, left - 1, tall - 2, { fill: "#8a7f6b2e" });
    let marks = "";
    const pitch = (right - left) / 10;
    for (let x = left - 4 * pitch; x < width; x += pitch) if (x > 3 && Math.abs(x - left) > 1 && Math.abs(x - right) > 1)
      marks += `M${x} ${lane - 10}v-3.5M${x} ${lane + 10}v3.5`;
    path(marks, "#8c8977", 0.9);
    path([left, right].map(x => `M${x} ${lane - 10}v-6M${x} ${lane + 10}v6`).join(""), ink, 1.6);
    for (const [y, name] of [[top + 12.5, "From"], [bottom - 4.5, "To"]]) {
      text(left, y, "Low", ink, 11.5);
      text(right, y, "High", ink, 11.5);
      text(width / 2, y, name, ink, 11.5);
    }
    draw.rect(1, lane - 9.5, width - 2, 19, { fill: linear("#0a0f11", "#263034") });
    p.rod(1, lane, width - 1, lane, 5, "steel", { shadow: false });

    const half = 8, stop = 11, parked = 3;
    for (const side of [-1, 1]) {
      const end = side < 0 ? left : right, x = clamp ? end + side * (half + stop / 2) : side < 0 ? parked + stop / 2 : width - parked - stop / 2;
      draw.rect(x - stop / 2, lane - 9, stop, 18, { radius: 2, fill: "#39454a", shadow: p.cast(1.2) });
      draw.rect(x - stop / 2 + 0.7, lane - 8.3, stop - 1.4, 16.4, { radius: 1.5, fill: linear("#fbfcfb", "#98a4a8") });
      p.screw(x, lane, 2.8);
    }
    if (Number.isFinite(part)) {
      const room = parked + stop + half, x = Math.max(room, Math.min(width - room, left + part * (right - left)));
      draw.rect(x - half, lane - 10, 2 * half, 20, { radius: 3, fill: "#0c1113", shadow: p.cast(1.6) });
      draw.rect(x - half + 0.8, lane - 9.2, 2 * half - 1.6, 18.2, { radius: 2.4, fill: linear("#66757a", "#1f292c") });
      path(`M${x + 0.8} ${lane - 15}V${lane + 16.5}`, "#0b101330", 1.8);
      path(`M${x} ${lane - 16}V${lane + 16.5}`, "#d3260f", 1.8);
    }
    p.lip(0, top, width, tall, { ends: 7 });
  });
  const scale = ui.fixed(width, height, body);
  return ui.ports(ui.ports(scale, { input: "value", at: line / height }), { output: "value", at: 1 - line / height });
}
