import { array, color, createMesh, createPoints, input, instruments, itemOf, lengthOf, members, number, plural, readBuffer, role, struct, transforms, ui, union, vector, vectors } from "@gemma/core";
import { assemble, bounds, drawing, pieces, silhouette, specimen, transform } from "@gemma/graphics";
import { around, blank, board, grip, hairline, picture, pin, settle, view } from "@gemma/graphics/board.js";
import { lookAround, solidScreen } from "./copies-screen.js";
import { copied, reachOf } from "./copies.js";
import { angles, home } from "./orbit.js";
import { drawnAt, moved, outsize, part, placeOf, placesOf, point, spots, whole } from "./places.js";
import { height, portrait, width } from "./portrait.js";
import { rowsOf, spanOf } from "./recipe.js";
import { fields, glass, letters, reading } from "./rows.js";

const { ceil, floor, hypot, log10, log2, max, min } = Math;
const wide = 254, sheet = { width, height };
const settings = ["amount", "move", "turn", "scale", "color", "opacity"];

const drawingsOf = given => Array.isArray(given) ? given : [given];
const changeOf = ({ move, turn, scale, color, opacity }) => placeOf({ position: move, rotation: turn, scale, color, opacity });
const kindsOf = shape => members(shape).flatMap(one => one.fields ? [one] : members(itemOf(one)));
const piece = struct({ position: union(vector(2), vector(3)), drawing: drawing() }, "text piece");
const isDrawn = shape => kindsOf(shape).every(({ fields }) => fields?.layers || fields?.drawing);

const centered = new WeakMap();
function pieceOf(item) {
  if (item.drawing) return item;
  if (!centered.has(item)) {
    const [left, bottom, right, top] = bounds(item) ?? [0, 0, 0, 0], position = [(left + right) / 2, (bottom + top) / 2];
    centered.set(item, { position, drawing: transform(item, [1, 0, 0, 1, -position[0], -position[1]]) });
  }
  return centered.get(item);
}
const turned = change => ({ ...change, transform: transforms.from({ rotation: change.rotation, scale: change.scale }) });
const posed = (piece, { position, transform, color, opacity }) => ({
  ...piece, position: piece.position.map((n, axis) => n + position[axis]), drawing: { layers: drawnAt(piece.drawing, transform, color, opacity) },
});

function arrange({ elements, amount, ...change }, drawn) {
  const list = drawn ? drawingsOf(elements) : placesOf(elements), { length } = list, by = changeOf(change);
  const shares = Array.isArray(amount) ? amount : new Array(length).fill(amount);
  if (shares.length !== length) return { fault: plural(shares.length, "strength") + " for " + plural(length, "item") };
  if (!drawn) return { shares, by, ...moved(list, by, shares) };
  if (outsize(by)) return { fault: outsize(by) };
  const parts = new Map(), partAt = share => parts.get(share) ?? parts.set(share, turned(part(by, share))).get(share);
  const from = list.map(pieceOf), to = from.map((piece, i) => shares[i] ? posed(piece, partAt(shares[i])) : piece);
  return { shares, by, from, drawing: assemble(to), elements: to.map((piece, i) => list[i].drawing ? piece : assemble([piece])) };
}

const boxAround = points => [0, 1].map(axis => points.reduce(([low, high], p) => [min(low, p[axis]), max(high, p[axis])], [Infinity, -Infinity]));
function rangeOf(list) {
  let low = Infinity, high = -Infinity;
  for (const n of list) low = min(low, n), high = max(high, n);
  return [low, high];
}

const rim = 34;
function stage(from, by) {
  const boxes = from.map(({ position: [x, y], drawing }) => ({ x, y, box: bounds(drawing) ?? [0, 0, 0, 0] }));
  const turn = transforms.from(by), rest = boxAround(boxes.flatMap(({ x, y, box: [l, b, r, t] }) => [[x + l, y + b], [x + r, y + t]]));
  const at = around(from.length ? [rest[0][0], rest[1][0], rest[0][1], rest[1][1]] : null, sheet, rim);
  const far = boxes.flatMap(({ x, y, box: [l, b, r, t] }) => [[l, b], [r, b], [r, t], [l, t]].map(corner => {
    const [u, v] = transforms.point(turn, corner);
    return max(...[x + u, y + v].map((n, axis) => Math.abs(n - at.center[axis]) * at.scale / ([width, height][axis] / 2 - 10)));
  }));
  const back = 2 ** ceil(log2(far.reduce((a, b) => max(a, b), 1)));
  return { boxes, at: view({ ...sheet, center: at.center, scale: at.scale / min(64, back) }) };
}

const bars = (amounts, wide, tall) => glass(draw => {
  const top = max(1, rangeOf(amounts)[1]), count = min(amounts.length, 120), step = (wide - 16) / count;
  let d = "";
  for (let i = 0; i < count; i++) {
    const high = max(1, (tall - 10) * max(0, amounts[floor(i * amounts.length / count)]) / top), x = 8 + i * step;
    d += `M${x.toFixed(2)} ${tall - 5}V${(tall - 5 - high).toFixed(2)}H${(x + step - min(1.4, step * 0.3)).toFixed(2)}V${tall - 5}Z`;
  }
  if (d) draw.path(d, { fill: instruments.mint });
});

function flat({ from, by, drawing, fault }, amount, { preview, locked }) {
  const { boxes, at } = stage(from ?? [], by ?? placeOf({ position: [0, 0] })), last = from?.at(-1), note = fault ?? (!last && "—");
  const rod = last && [last.position, vectors.plus(last.position, by.position)].map(at.at);
  const base = (p, size) => {
    blank(p, size);
    if (from) hairline(p, silhouette(from), at, sheet);
    if (!from || !Array.isArray(amount)) return;
    const rows = new Map(boxes.map(({ y }) => [y, Infinity]));
    for (const { y, box } of boxes) rows.set(y, min(rows.get(y), y + box[1]));
    const track = share => boxes.map(({ x, y, box: [left, , right] }, i) => {
      const [x0, y0] = at.at([x + left, rows.get(y)]), long = ((right - left) * at.scale * share(i)).toFixed(2);
      return `M${x0.toFixed(2)} ${(y0 + 4).toFixed(2)}h${long}v2.6h${-long}Z`;
    }).join("");
    if (boxes.length) p.draw.path(track(() => 1), { fill: "#6cc9a750" }), p.draw.path(track(i => max(0, min(1, amount[i]))), { fill: "#3fae88" });
  };
  return board({ ...sheet, note, sheet: base, picture: drawing && picture([drawing], sheet, at) }, p => {
    if (preview) p.veil({ ground: instruments.paper });
    for (const [i, dx, dy] of [[0, 15, 0], [1, 0, -15]]) p.line(width - 26, height - 14, width - 26 + dx, height - 14 + dy, instruments.axisInk[i], 2);
    hairline(p, silhouette([posed(last, turned({ ...by, opacity: 1 }))]), at, sheet, { stroke: "#1a2023a0", fill: "#1a202318" });
    p.rod(...rod[0], ...rod[1], 3);
    pin(p, rod[1], { locked });
  }, note || locked ? [] : [grip(rod[1], "move")]);
}

let mark;
function marker() {
  const [top, low, ...round] = [[0, 0.65, 0], [0, -0.35, 0], [0.3, 0, 0], [0, 0, -0.18], [-0.3, 0, 0], [0, 0, 0.18]];
  const sides = round.flatMap((a, i) => [[top, round[(i + 3) % 4], a], [low, a, round[(i + 3) % 4]]]);
  return mark ??= createMesh({ position: vector(3) }, { position: sides.flat(2) });
}
function gapOf(position) {
  const count = position.length / 3 - 1, step = max(1, ceil(count / 1000)), gaps = [];
  for (let i = 0; i < count; i += step) {
    const at = 3 * i, gap = hypot(position[at + 3] - position[at], position[at + 4] - position[at + 1], position[at + 5] - position[at + 2]);
    if (gap) gaps.push(gap);
  }
  return gaps.sort((a, b) => a - b)[gaps.length >> 1] ?? 1;
}
function solid({ places, by, shares, fault }, given, view) {
  if (fault) return { fault };
  const own = placesOf(given), position = readBuffer(own, "position"), size = 0.75 * gapOf(position);
  const thing = { geometry: marker(), placement: transforms.from({ scale: [size, size, size] }) };
  const far = n => n > 1.25 ? 2 ** ceil(log2(n)) : 1, [low, high] = rangeOf(shares), top = far(high), lowest = 1 - far(1 - low);
  const steps = Array.from({ length: 13 }, (_, i) => part(by, lowest + (top - lowest) * i / 12));
  const ways = createPoints({ position: vector(3), rotation: vector(3) }, { position, rotation: readBuffer(own, "rotation") });
  const reach = [steps, ways].reduce((box, list) => spanOf(box, rowsOf(placesOf(list), [0, 0, 0])), reachOf([thing]));
  return portrait([copied(thing, places, "Origin").copies], view, { box: reach });
}

export default {
  name: "Pose",
  description: "Move, turn, scale and tint each item of a list by a strength of its own",
  tags: ["text", "letters", "words", "lines", "title", "reveal", "kinetic", "typography", "drawing", "copies", "places", "transform", "move", "shift",
    "offset", "rotate", "scale", "tint", "color", "opacity", "fade", "stagger", "falloff", "wave", "per element", "animation", "2d", "3d"],
  accent: "#8fd0c0",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round">
    <path d="M2 10.5H7V15.5H2Z"/><path d="M11.4 2 16 5.2 12.8 9.8 8.2 6.6Z" fill="currentColor"/><path d="M9.5 13.5h6M13.2 11.2l2.3 2.3-2.3 2.3" stroke-linecap="round"/>
  </svg>`,
  inputs: {
    elements: union(drawing(), array(union(drawing(), piece)), spots, array(point)),
    amount: input(union(number(), array(number())), 1),
    move: input(union(vector(2), vector(3)), [0, 0, 0]),
    turn: input(union(number(), vector(3)), [0, 0, 0]),
    scale: input(union(number(), vector(2), vector(3)), [1, 1, 1]),
    color: role("optional", color()),
    opacity: input(number(), 1),
  },
  config: { view: home },
  validate: {
    amount: value => typeof value === "number", move: value => value.length === 3,
    turn: value => value.length === 3, scale: value => value.length === 3,
    view: angles,
  },
  outputs({ shapes: { elements }, connected }) {
    if (!connected.includes("elements")) return { drawing: drawing(), elements: pieces() };
    if (elements.fields?.layers) return { drawing: drawing() };
    const drawn = isDrawn(elements), kinds = drawn ? kindsOf(elements) : [struct({ ...Object.assign({}, ...kindsOf(elements).map(kind => kind.fields)), ...whole }, "place")];
    return { ...(drawn && { drawing: drawing() }), elements: array(kinds.length > 1 ? union(...kinds) : kinds[0], lengthOf(elements)) };
  },
  labels: { inputs: { elements: "Items", amount: "Strength" }, outputs: { elements: "Items" } },
  pixels: [],
  execute({ inputs, shapes, connected, config, report }) {
    if (["elements", ...settings].some(key => inputs[key] == null && (key !== "color" || connected.includes(key)))) return null;
    const drawn = isDrawn(shapes.elements), made = arrange(inputs, drawn), { fault, places, elements, drawing } = made;
    if (!drawn) report(() => solid(made, inputs.elements, config.view));
    return fault ? null : places ? { elements: places } : inputs.elements.layers ? { drawing } : { drawing, elements };
  },
  actions: {
    look: lookAround,
    move({ start, inputs, connected, dx, dy, shift }) {
      const given = connected.includes("elements") ? inputs.elements : specimen();
      const values = Object.fromEntries(settings.map(key => [key, connected.includes(key) ? inputs[key] : start[key]]));
      if (!given || !dx && !dy || settings.some(key => values[key] === null)) return {};
      const from = drawingsOf(given).map(pieceOf), { at } = stage(from, changeOf(values)), own = from.at(-1)?.position ?? [0, 0], reach = 22 / at.scale, way = shift ? 0.1 : 1;
      const [x, y] = [dx * reach * way, -dy * reach * way].map((n, axis) => {
        const half = ([width, height][axis] / 2 - 8) / at.scale, low = at.center[axis] - half - own[axis];
        return settle(max(low, min(low + 2 * half, start.move[axis] + n)), 10 ** floor(log10(reach)), shift);
      });
      return { move: [x, y, start.move[2]] };
    },
  },
  display(context) {
    const { ports, report, error } = context, preview = !ports.elements.connected, given = preview ? specimen() : ports.elements.value;
    const values = Object.fromEntries(settings.map(key => [key, instruments.sample(context, key)])), { amount } = values;
    const drawn = preview || isDrawn(ports.elements.shape), missing = !given || settings.some(key => ports[key].connected && values[key] === null);
    const made = missing || !drawn ? {} : arrange({ ...values, elements: given }, drawn);
    const count = (kind, one) => drawn && given.every(kind) && plural(given.length, one);
    const told = preview || !given ? "—" : given.layers ? "Drawing"
      : count(item => item?.text !== undefined, "text piece") || count(item => item?.layers || item?.drawing, "drawing") || plural(given.length, "place");
    const row = (key, cells) => ui.ports(ui.row(cells), { input: key }), depth = !preview && drawn ? null : 2;
    return [ui.row([
      ui.column([
        ui.ports(reading(told, !preview && given, wide), { input: "elements" }),
        Array.isArray(amount) ? row("amount", [ui.fixed(wide, 28, bars(amount, wide, 28))])
          : instruments.scaleField(context, "amount", { width: wide, step: 0.01, span: [0, 1] }),
        ui.column([
          ui.column([letters([0, 1, 2]), row("move", fields(context, "move", [0, 1, depth]))], { gap: "tight" }),
          row("turn", fields(context, "turn", [0, 1, 2])),
          row("scale", fields(context, "scale", [0, 1, depth])),
        ], { gap: "normal" }),
        ui.ports(instruments.colorField(context, "color", { width: wide }), { input: "color" }),
        instruments.scaleField(context, "opacity", { width: wide, format: "percentage", min: 0, max: 1, span: [0, 1] }),
      ]),
      instruments.mount(drawn ? flat(made, amount, { preview, locked: ports.move.connected }) : solidScreen(report, { error }),
        {}, ports.elements.shape?.fields?.layers ? { drawing: height / 2 } : drawn ? { drawing: (height - instruments.jack) / 2, elements: (height + instruments.jack) / 2 } : { elements: height / 2 }),
    ], { gap: "section", align: "start" })];
  },
};
