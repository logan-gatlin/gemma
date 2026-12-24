import { choice, input, instruments, number, ui, vector } from "@gemma/core";
import { board, clip, grip, outline, pin, rescale, settle, shutter, squareRule, view } from "./board.js";
import { ellipse, line, maxSides, polygon, rectangle } from "./outlines.js";
import { path } from "./path.js";

const shapes = {
  line: { print: "Line", outline: line, uses: [] },
  rectangle: { print: "Rect", outline: rectangle, uses: ["corner"] },
  ellipse: { print: "Oval", outline: ellipse, uses: [] },
  polygon: { print: "Poly", outline: polygon, uses: ["corner", "sides"] },
};
const names = Object.keys(shapes), accent = "#6db8ff";
const size = { width: 212, height: 110 };
const settled = (config, shift, values) => Object.fromEntries(Object.entries(values)
  .map(([key, value]) => [key, Array.isArray(value) ? value.map(n => settle(n, config.square, shift)) : settle(value, config.square, shift)]));

function draw(values) {
  const { outline, uses } = shapes[values.shape] ?? {};
  if (!outline || ["position", "width", "height", ...uses].some(key => values[key] === null)) return null;
  return { contours: [outline(values)] };
}

function travel({ config, dx, dy, shift }, r = 11) {
  const reach = 2 * r / view({ ...size, square: config.square }).scale * (shift ? 0.1 : 1);
  return [dx * reach, -dy * reach];
}

const pull = side => event => {
  const { start, inputs, connected, shift } = event, moved = travel(event);
  if (!moved[0] && !moved[1]) return {};
  const tidy = n => Number(n.toFixed(6)) || 0, position = [...start.position], size = {};
  ["width", "height"].forEach((key, axis) => {
    if (connected.includes(key)) return;
    const middle = (inputs.position ?? start.position)[axis], half = side * start[key] / 2;
    const end = settle(middle + half + moved[axis], start.square, shift);
    const other = connected.includes("position") ? 2 * middle - end : middle - half;
    position[axis] = tidy((end + other) / 2);
    size[key] = tidy(side * (end - other));
  });
  return { position, ...size };
};

export default {
  name: "Shape",
  description: "A line, rectangle, ellipse or polygon as a path",
  tags: ["path", "line", "rectangle", "square", "ellipse", "circle", "oval", "polygon", "triangle", "outline", "vector"],
  accent,
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke-width="1.6" stroke-linejoin="round">
    <circle cx="6.4" cy="6.4" r="4.6" stroke="#6db8ff"/><path d="M7.5 9.5H16V16H7.5Z" stroke="#ffd27a"/>
  </svg>`,
  inputs: {
    shape: input(choice(...names), "rectangle"),
    position: input(vector(2), [0, 0]),
    width: input(number(), 400),
    height: input(number(), 300),
    corner: input(number(), 0),
    sides: input(number(), 6),
  },
  outputs: { path: path() },
  config: { square: 100 },
  validate: { square: squareRule },
  pixels: false,
  execute({ inputs }) {
    const path = draw(inputs);
    return path && { path };
  },
  actions: {
    rescale,
    move(event) {
      const [x, y] = travel(event), { position } = event.start;
      return x || y ? settled(event.start, event.shift, { position: [position[0] + x, position[1] + y] }) : {};
    },
    resize(event) {
      const [x, y] = travel(event), { width, height } = event.start;
      return x || y ? settled(event.start, event.shift, { width: Math.max(0, width + 2 * x), height: Math.max(0, height - 2 * y) }) : {};
    },
    first: pull(-1),
    last: pull(1),
  },
  display(context) {
    const { config, ports } = context, locked = key => ports[key].connected;
    const values = Object.fromEntries(Object.keys(ports).map(key => [key, instruments.sample(context, key)]));
    const path = context.output("path") ?? draw(values), at = view({ ...size, square: config.square });
    const { shape } = values, uses = shapes[shape]?.uses ?? [], pins = [];
    if (path) {
      const [x, y] = values.position, w = values.width / 2, h = values.height / 2;
      const sized = locked("width") && locked("height");
      if (shape === "line") pins.push({ at: [x - w, y - h], action: "first", locked: sized }, { at: [x + w, y + h], action: "last", locked: sized });
      else pins.push({ at: [x + Math.abs(w), y - Math.abs(h)], action: "resize", locked: sized });
      pins.push({ at: [x, y], action: "move", locked: locked("position"), cross: true });
    }
    const shown = pins.map(({ at: place, ...pin }) => ({ ...pin, at: at.at(place) }))
      .filter(({ at: [x, y] }) => x > -6 && x < size.width + 6 && y > -6 && y < size.height + 6);
    const face = board({ ...size, square: config.square, keys: "rescale" }, p => {
      if (!path) return;
      outline(p, path, at, size, accent);
      if (shape === "ellipse" || shape === "polygon") {
        const [x, y] = values.position, w = Math.abs(values.width / 2), h = Math.abs(values.height / 2);
        for (const box of clip([[x - w, y - h], [x + w, y - h], [x + w, y + h], [x - w, y + h]].map(at.at), size, true))
          p.path(`M${box.map(point => point.join(" ")).join("L")}Z`, "#5d6a6e70", 0.8);
      }
      for (const { at, ...options } of shown) pin(p, at, options);
    }, shown.filter(pin => !pin.locked).map(({ at, action }) => grip(at, action)));
    const setting = (key, label, options) => uses.includes(key) ? ui.number(key, { label, ...options }) : shutter(key, label);
    const coordinate = (label, index) => [ui.legend(label), ui.item("position", { index, label: "", compact: true })];
    return [
      ui.ports(face, { output: "path" }),
      instruments.bank("shape", names, { labels: names.map(name => shapes[name].print) }),
      ui.column([
        ui.ports(ui.row([...coordinate("X", 0), ...coordinate("Y", 1)]), { input: "position" }),
        ui.number("width", { label: "Width", step: 10 }),
        ui.number("height", { label: "Height", step: 10 }),
        setting("corner", "Corner", { step: 5, min: 0 }),
        setting("sides", "Sides", { format: "integer", min: 3, max: maxSides }),
      ]),
    ];
  },
};
