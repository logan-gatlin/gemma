import { array, clamp, color, createPoints, gp, input, instruments, itemOf, lengthOf, literal, members, memo, mustMatch, number, output, plural, rangeOf, readBuffer, struct, transforms, ui, union, vector, vectors } from "@gemma/core";
import { assemble, bounds, drawing, pieces, silhouette, specimen } from "@gemma/graphics";
import { around, blank, board, hairline, picture, pin } from "@gemma/graphics/board.js";
import { boxOf, frozen, mapped } from "@gemma/graphics/drawing.js";
import { solidScreen } from "./copies-screen.js";
import { copied, reachOf } from "./copies.js";
import { marker } from "./marker.js";
import { angles, home, lookAround } from "./orbit.js";
import { bounded, drawnAt, moved, part, placeOf, placesOf, spotsShape, whole, withoutGaps } from "./places.js";
import { height, portrait, width } from "./portrait.js";
import { rowsOf, spanOf } from "./recipe.js";
import { glass } from "./rows.js";

const { ceil, floor, hypot, log2, max, min } = Math;
const wide = 254, sheet = { width, height };
const settings = ["strength", "move", "rotation", "scale", "color", "opacity"];

const drawingsOf = given => Array.isArray(given) ? given : [given];
const several = tint => Array.isArray(tint) && typeof tint[0] !== "number";
const changeOf = ({ move, rotation, scale, color, opacity }) => {
  const change = placeOf({ position: move, rotation, scale, color: several(color) ? null : color, opacity });
  return several(color) ? { ...change, colors: color.map(color => placeOf({ position: [0, 0], color }).color) } : change;
};
const colorOf = ({ inputs, config, connected }) => connected.includes("color") ? inputs.color : config.color;
const lacks = (values, connected) => settings.some(key => values[key] === null && (key !== "color" || connected.includes(key)));
const kindsOf = shape => members(shape).flatMap(one => one.fields ? [one] : members(itemOf(one)));
const piece = struct({ position: union(vector(2), vector(3)), drawing: drawing() }, "text piece");
const isDrawn = shape => kindsOf(shape).every(({ fields }) => fields?.layers || fields?.drawing);
const placed = (kinds = []) => struct({ ...Object.assign({}, ...kinds.map(kind => kind.fields)), ...whole }, "place");

const centered = memo(item => {
  const [left, bottom, right, top] = bounds(item) ?? [0, 0, 0, 0], position = [(left + right) / 2, (bottom + top) / 2];
  return { position, drawing: mapped(item, [1, 0, 0, 1, -position[0], -position[1]]) };
});
const piecesOf = memo(given => drawingsOf(given).map(item => item.drawing ? item : centered(item)));
const turned = change => ({ ...change, transform: transforms.from({ rotation: change.rotation, scale: change.scale }) });
const drawnBy = (drawing, { transform, color, opacity }) => ({ layers: drawnAt(drawing, transform, color, opacity) });
const posed = (piece, change, drawing = drawnBy(piece.drawing, change)) => ({ ...piece, position: piece.position.map((n, axis) => n + change.position[axis]), drawing });
const poses = memo(() => ({ key: null, drawing: null, piece: null, made: null }));
function poseOf(piece, change) {
  const known = poses(piece.drawing);
  if (known.key !== change.key) Object.assign(known, { key: change.key, drawing: frozen(drawnBy(piece.drawing, change)), piece: null });
  if (known.piece !== piece) Object.assign(known, { piece, made: frozen(posed(piece, change, known.drawing)) });
  return known.made;
}

const sharesOf = (strength, { length }) => Array.isArray(strength) ? Float64Array.from(strength) : new Array(length).fill(strength);
function arrange({ items, strength, ...change }, drawn) {
  const list = drawn ? drawingsOf(items) : placesOf(items), by = bounded(changeOf(change)), shares = sharesOf(strength, list);
  mustMatch(["Strength", "Items"], shares, list);
  if (by.colors) mustMatch(["Color", "Items"], by.colors, list);
  if (!drawn) return { items: moved(list, by, shares) };
  const parts = new Map(), { colors, ...rest } = by, all = JSON.stringify(rest);
  const partAt = (share, color = by.color) => {
    const key = colors ? `${share} ${color}` : share;
    return parts.get(key) ?? parts.set(key, { ...turned(part({ ...rest, color }, share)), key: all + key }).get(key);
  };
  const from = piecesOf(items), to = from.map((piece, i) => shares[i] ? poseOf(piece, partAt(shares[i], colors?.[i])) : piece);
  return { shares, by, from, drawing: assemble(to), items: to.map((piece, i) => list[i].drawing ? piece : assemble([piece])) };
}

const boxAround = points => [0, 1].map(axis => rangeOf(points.map(p => p[axis])));

const outlineOf = memo(silhouette);
const boxesOf = memo(from => from.map(({ position: [x, y], drawing }) => ({ x, y, box: boxOf(drawing) })));

const rim = 34;
function stage(from, by, still = back => back) {
  const boxes = boxesOf(from), turn = transforms.from(by), rest = boxAround(boxes.flatMap(({ x, y, box: [l, b, r, t] }) => [[x + l, y + b], [x + r, y + t]]));
  const at = around(from.length ? [rest[0][0], rest[1][0], rest[0][1], rest[1][1]] : null, sheet, rim);
  const far = boxes.flatMap(({ x, y, box: [l, b, r, t] }) => [[l, b], [r, b], [r, t], [l, t]].map(corner => {
    const [u, v] = transforms.point(turn, corner);
    return max(...[x + u, y + v].map((n, axis) => Math.abs(n - at.center[axis]) * at.scale / ([width, height][axis] / 2 - 10)));
  }));
  const back = min(64, 2 ** ceil(log2(far.reduce((a, b) => max(a, b), 1))));
  return { boxes, at: gp.view(sheet, at.scale / still(back), at.center) };
}

const swatches = (colors, wide, tall) => glass(draw => {
  const count = min(colors.length, 120), step = (wide - 16) / count;
  for (let i = 0; i < count; i++) {
    const fill = instruments.colorHex(colors[floor(i * colors.length / count)]);
    if (fill) draw.rect(8 + i * step, 6, step + (i < count - 1 ? 0.3 : 0), tall - 12, { fill });
  }
});
const bars = (amounts, wide, tall) => glass(draw => {
  const top = max(1, rangeOf(amounts)[1]), count = min(amounts.length, 120), step = (wide - 16) / count;
  let d = "";
  for (let i = 0; i < count; i++) {
    const high = max(1, (tall - 10) * max(0, amounts[floor(i * amounts.length / count)]) / top), x = 8 + i * step;
    d += `M${x.toFixed(2)} ${tall - 5}V${(tall - 5 - high).toFixed(2)}H${(x + step - min(1.4, step * 0.3)).toFixed(2)}V${tall - 5}Z`;
  }
  if (d) draw.path(d, { fill: instruments.mint });
});

function flat({ from, by, drawing, fault }, strength, { veiled, locked, keep }) {
  const still = back => instruments.travel("back", keep(back, old => old >= back));
  const { boxes, at } = stage(from ?? [], by ?? placeOf({ position: [0, 0] }), still), last = from?.at(-1), note = !last && "—";
  const rod = last && [last.position, vectors.plus(last.position, by.position)].map(at.at);
  const base = (p, size) => {
    blank(p, size);
    if (from) hairline(p, outlineOf(from), at, sheet);
    if (!from || !Array.isArray(strength)) return;
    const rows = new Map(boxes.map(({ y }) => [y, Infinity]));
    for (const { y, box } of boxes) rows.set(y, min(rows.get(y), y + box[1]));
    const track = share => boxes.map(({ x, y, box: [left, , right] }, i) => {
      const [x0, y0] = at.at([x + left, rows.get(y)]), long = ((right - left) * at.scale * share(i)).toFixed(2);
      return `M${x0.toFixed(2)} ${(y0 + 4).toFixed(2)}h${long}v2.6h${-long}Z`;
    }).join("");
    if (boxes.length) p.draw.path(track(() => 1), { fill: "#6cc9a750" }), p.draw.path(track(i => clamp(strength[i])), { fill: "#3fae88" });
  };
  return board({ ...sheet, note, fault, sheet: base, picture: drawing && picture([drawing], sheet, at) }, p => {
    if (veiled) p.veil({ ground: instruments.paper });
    for (const [i, dx, dy] of [[0, 15, 0], [1, 0, -15]]) p.line(width - 26, height - 14, width - 26 + dx, height - 14 + dy, instruments.axisInk[i], 2);
    hairline(p, silhouette([posed(last, turned({ ...by, opacity: 1 }))]), at, sheet, { stroke: "#1a2023a0", fill: "#1a202318" });
    p.rod(...rod[0], ...rod[1], 3);
    pin(p, rod[1], { locked });
  }, note ? [] : [instruments.grip(rod[1], !locked && "move")]);
}

function gapOf(position) {
  const count = position.length / 3 - 1, step = max(1, ceil(count / 1000)), gaps = [];
  for (let i = 0; i < count; i += step) {
    const at = 3 * i, gap = hypot(position[at + 3] - position[at], position[at + 4] - position[at + 1], position[at + 5] - position[at + 2]);
    if (gap) gaps.push(gap);
  }
  return gaps.sort((a, b) => a - b)[gaps.length >> 1] ?? 100;
}
function solid(places, { items, strength, ...change }, view) {
  const own = placesOf(items), by = bounded(changeOf(change)), shares = sharesOf(strength, own), position = readBuffer(own, "position"), size = 0.75 * gapOf(position);
  const thing = marker(size);
  const far = n => n > 1.25 ? 2 ** ceil(log2(n)) : 1, [low, high] = rangeOf(shares), top = far(high), lowest = 1 - far(1 - low);
  const steps = Array.from({ length: 13 }, (_, i) => part(by, lowest + (top - lowest) * i / 12));
  const ways = createPoints({ position: vector(3), rotation: vector(3) }, { position, rotation: readBuffer(own, "rotation") });
  const reach = [steps, ways].reduce((box, list) => spanOf(box, rowsOf(placesOf(list), [0, 0, 0])), reachOf([thing]));
  return portrait([copied(thing, places, "Origin").copies], view, { box: reach });
}

export default {
  name: "Pose",
  description: "Move, turn, scale and tint each item of a list by a strength of its own",
  tags: ["letters", "text", "lines", "kinetic", "title", "reveal", "words", "drawing", "per element", "copies", "places", "transform", "typography",
    "move", "shift", "offset", "rotate", "scale", "tint", "color", "opacity", "fade", "stagger", "falloff", "wave", "animation", "2d", "3d", "turn", "alternate", "every other"],
  accent: "#8fd0c0",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round">
    <path d="M2 10.5H7V15.5H2Z"/><path d="M11.4 2 16 5.2 12.8 9.8 8.2 6.6Z" fill="currentColor"/><path d="M9.5 13.5h6M13.2 11.2l2.3 2.3-2.3 2.3" stroke-linecap="round"/>
  </svg>`,
  inputs: {
    items: input(union(drawing(), array(union(drawing(), piece)), spotsShape), null, "The drawings, text pieces or places to change."),
    strength: input(union(number(), array(union(number(), literal(null)))), 1, "How much of the change each item gets, from 0 to 1."),
    move: input(union(vector(2), vector(3)), [0, 0, 0], "How far the items move."),
    rotation: input(union(number(), vector(3)), [0, 0, 0], "How far each item is turned, in degrees."),
    scale: input(union(number(), vector(2), vector(3)), [1, 1, 1], "How large each item is, where 1 is unchanged."),
    color: input(union(color(), array(union(color(), literal(null)))), null, "The color the items take on, or a color for each.", { role: "override" }),
    opacity: input(number(), 1, "How solid the items are, from 0 for clear to 1."),
  },
  config: { view: home, color: null },
  view: ["view"],
  validate: {
    color: union(color(), literal(null)),
    strength: number(), move: vector(3), rotation: vector(3), scale: vector(3),
    view: angles,
  },
  outputs({ shapes: { items }, connected }) {
    if (!connected.includes("items")) return {
      drawing: output(drawing(), "All changed items as one drawing."),
      items: output(union(pieces(), array(drawing()), array(placed())), "The changed items, one by one."),
    };
    if (items.fields?.layers) return { drawing: output(drawing(), "All changed items as one drawing.") };
    const drawn = isDrawn(items), kinds = drawn ? kindsOf(items) : [placed(kindsOf(items))];
    return {
      ...(drawn && { drawing: drawing() }),
      items: output(array(kinds.length > 1 ? union(...kinds) : kinds[0], lengthOf(items)), "The changed items, one by one."),
    };
  },
  execute({ inputs, shapes, connected, config }) {
    if (inputs.items === null || lacks(inputs, connected)) return null;
    const { items, drawing } = arrange({ ...inputs, color: colorOf({ inputs, config, connected }) }, isDrawn(shapes.items));
    return !drawing ? { items } : inputs.items.layers ? { drawing } : { drawing, items };
  },
  preview: ({ inputs, outputs: { items }, config, connected, shapes }) =>
    items && !isDrawn(shapes.items) ? solid(items, { ...inputs, color: colorOf({ inputs, config, connected }) }, config.view) : null,
  actions: {
    look: lookAround,
    move({ start, connected, dx, dy, settled }) {
      const given = connected.includes("items") ? start.items : specimen();
      if (!given || !dx && !dy || lacks(start, connected)) return {};
      const from = piecesOf(given), { at } = stage(from, changeOf(start)), own = from.at(-1)?.position ?? [0, 0], unit = 1 / at.scale;
      const [x, y] = [dx, -dy].map((way, axis) => {
        const half = ([width, height][axis] / 2 - 8) * unit, low = at.center[axis] - half - own[axis];
        return way ? settled(max(low, min(low + 2 * half, start.move[axis] + way * unit)), unit) : start.move[axis];
      });
      return { move: [x, y, start.move[2]] };
    },
  },
  display(context) {
    const { ports, preview, error } = context, veiled = !ports.items.connected, given = veiled ? specimen() : ports.items.value;
    const values = Object.fromEntries(settings.map(key => [key, instruments.sample(context, key)])), { strength } = values;
    const drawn = veiled || isDrawn(ports.items.shape), missing = !given || lacks(values, settings.filter(key => ports[key].connected));
    const made = missing || !drawn ? {} : instruments.attempt(() => arrange({ ...values, items: given }, drawn));
    const count = (kind, one) => drawn && given.every(kind) && plural(given.length, one);
    const told = veiled || !given ? null : given.layers ? "Drawing"
      : count(item => item?.text !== undefined, "text piece") || count(item => item?.layers || item?.drawing, "drawing") || plural(withoutGaps(given).length, "place");
    const axes = ["X", "Y", "Z"], used = !veiled && drawn ? 2 : 3;
    return [ui.row([
      ui.column([
        ui.ports(ui.readout(told, { width: wide }), { input: "items" }),
        Array.isArray(strength) ? ui.ports(ui.fixed(wide, 28, bars(strength, wide, 28)), { input: "strength" })
          : ui.number("strength", { format: "percentage", span: [0, 1] }),
        ui.vector("move", axes, { step: 1, used }),
        ui.vector("rotation", axes, { unit: "°", step: 1, from: Number.isFinite(values.rotation) ? [0, 0, values.rotation] : [] }),
        ui.vector("scale", axes, { step: 0.01, used }),
        ui.ports(several(values.color) ? ui.fixed(wide, 28, swatches(values.color, wide, 28)) : instruments.colorField(context, "color", { width: wide }), { input: "color" }),
        ui.number("opacity", { format: "percentage", min: 0, max: 1, span: [0, 1] }),
      ]),
      instruments.mount(drawn ? flat(made, strength, { veiled, locked: ports.move.connected, keep: context.keep }) : solidScreen(preview, { error }),
        {}, ports.items.shape?.fields?.layers ? { drawing: height / 2 } : drawn ? { drawing: (height - instruments.jack) / 2, items: (height + instruments.jack) / 2 } : { items: height / 2 }),
    ], { gap: "section", align: "start" })];
  },
};
