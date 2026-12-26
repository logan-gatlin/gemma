import { array, clamp, color, createPoints, gp, input, instruments, itemOf, lengthOf, literal, members, memo, mustMatch, node, number, output, plural, rangeOf, readBuffer, struct, transforms, ui, union, vector, vectors, type Bounds, type Color, type Face, type Filled, type Kind, type Numbers, type Output, type Size, type Tools, type Transform, type ValueOf, type Vector2, type Vector3 } from "@gemma/core";
import { assemble, bounds, drawing, pieces, silhouette, specimen } from "@gemma/graphics";
import { around, blank, board, hairline, picture, pin } from "@gemma/graphics/board.ts";
import { boxOf, frozen, mapped, type Drawing } from "@gemma/graphics/drawing.ts";
import { solidScreen } from "./copies-screen.ts";
import { copied, reachOf } from "./copies.ts";
import { markerFor } from "./marker.ts";
import { angles, home, lookAround } from "./orbit.ts";
import { bounded, drawnAt, moved, part, placeOf, placesOf, spotsShape, whole, withoutGaps, type Change, type Colored, type Places, type Settled } from "./places.ts";
import { height, portrait, width } from "./portrait.ts";
import { rowsOf, spanOf } from "./recipe.ts";
import { glass } from "./rows.ts";

type Piece = ValueOf<typeof piece>;
type Item = Drawing | Piece;
type Items = Drawing | readonly Item[];
type Tints = readonly (Color | null)[];
type Strength = number | readonly (number | null)[];
type Turned = Change & { readonly transform: Transform<3> };
interface Look { readonly move: Vector2 | Vector3; readonly rotation: number | Vector3; readonly scale: number | Vector2 | Vector3; readonly color: Color | Tints | null; readonly opacity: number }
interface Setting extends Look { readonly strength: Strength; readonly items: Items | Places }
type Moved = Settled | readonly Item[];
interface Arranged { readonly items: Moved; readonly drawing?: Drawing; readonly from?: readonly Piece[]; readonly by?: Colored }
interface Known { key: string | null; drawing: Drawing | null; piece: Piece | null; made: Piece | null }
const { ceil, floor, log2, max, min } = Math;
const wide = 254, sheet = { width, height };
const settings = ["strength", "move", "rotation", "scale", "color", "opacity"] as const;

const drawingsOf = (given: Items) => "layers" in given ? [given] : given;
const several = (tint: Color | Tints | null): tint is Tints => Array.isArray(tint) && typeof tint[0] !== "number";
const changeOf = ({ move, rotation, scale, color, opacity }: Look): Colored => {
  const change = placeOf({ position: move, rotation, scale, color: several(color) ? null : color, opacity });
  return several(color) ? { ...change, colors: color.map(color => placeOf({ position: [0, 0], color }).color) } : change;
};
const colorOf = ({ inputs, config, connected }: { readonly inputs: Pick<Look, "color">; readonly config: { readonly color: Color | null }; readonly connected: readonly string[] }) => connected.includes("color") ? inputs.color : config.color;
const ready = <T extends { readonly [K in typeof settings[number]]: unknown }>(values: T, connected: readonly string[]): values is Filled<T, "strength" | "move" | "rotation" | "scale" | "opacity"> =>
  settings.every(key => values[key] !== null || key === "color" && !connected.includes(key));
const kindsOf = (shape: Kind) => members(shape).flatMap(one => one.fields ? [one] : members(itemOf(one)));
const piece = struct({ position: union(vector(2), vector(3)), drawing: drawing() }, "text piece");
const isDrawn = (shape: Kind) => kindsOf(shape).every(({ fields }) => fields?.layers || fields?.drawing);
const placed = (kinds: readonly Kind[] = []) => struct({ ...Object.assign({}, ...kinds.map(kind => kind.fields)), ...whole }, "place");

const centered = memo((item: Drawing): Piece => {
  const [left, bottom, right, top] = bounds(item) ?? [0, 0, 0, 0], position: Vector2 = [(left + right) / 2, (bottom + top) / 2];
  return { position, drawing: mapped(item, [1, 0, 0, 1, -position[0], -position[1]]) };
});
const piecesOf = memo((given: Items) => drawingsOf(given).map(item => "drawing" in item ? item : centered(item)));
const turned = (change: Change): Turned => ({ ...change, transform: transforms.from({ rotation: change.rotation, scale: change.scale }) });
const drawnBy = (drawing: Drawing, { transform, color, opacity }: Turned) => ({ layers: drawnAt(drawing, transform, color, opacity) });
const posed = (piece: Piece, change: Turned, drawing: Drawing = drawnBy(piece.drawing, change)): Piece => ({ ...piece, position: vectors.plus(piece.position, change.position), drawing });
const poses = memo((): Known => ({ key: null, drawing: null, piece: null, made: null }));
function poseOf(piece: Piece, change: Turned & { readonly key: string }): Piece {
  const known = poses(piece.drawing), kept = known.key === change.key ? known.drawing : null, drawing = kept ?? frozen(drawnBy(piece.drawing, change));
  if (kept && known.piece === piece && known.made) return known.made;
  const made = frozen(posed(piece, change, drawing));
  Object.assign(known, { key: change.key, drawing, piece, made });
  return made;
}

const sharesOf = (strength: Strength, { length }: { readonly length: number }): Numbers | Float64Array => typeof strength === "number" ? new Array(length).fill(strength) : Float64Array.from(strength, n => n ?? 0);
function arrange({ items, strength, ...change }: Setting, drawn: boolean): Arranged {
  const list = drawn ? drawingsOf(items as Items) : placesOf(items as Places), by = bounded(changeOf(change)), shares = sharesOf(strength, list);
  mustMatch(["Strength", "Items"], shares, list);
  if (by.colors) mustMatch(["Color", "Items"], by.colors, list);
  if ("points" in list) return { items: moved(list, by, shares) };
  const parts = new Map<string | number, Turned & { readonly key: string }>(), { colors, ...rest } = by, all = JSON.stringify(rest);
  const partAt = (share: number, color = by.color) => {
    const key = colors ? `${share} ${color}` : share;
    let made = parts.get(key);
    if (!made) parts.set(key, made = { ...turned(part({ ...rest, color }, share)), key: all + key });
    return made;
  };
  const from = piecesOf(items as Items), to = from.map((piece, i) => shares[i] ? poseOf(piece, partAt(shares[i], colors?.[i])) : piece);
  return { by, from, drawing: assemble(to), items: to.map((piece, i) => "drawing" in list[i] ? piece : assemble([piece])) };
}

const boxAround = (points: readonly Vector2[]) => [0, 1].map(axis => rangeOf(points.map(p => p[axis])));

const outlineOf = memo(silhouette);
const boxesOf = memo((from: readonly Piece[]) => from.map(({ position: [x, y], drawing }) => ({ x, y, box: boxOf(drawing) })));

const rim = 34;
function stage(from: readonly Piece[], by: Change, still = (back: number) => back) {
  const boxes = boxesOf(from), turn = transforms.from(by), rest = boxAround(boxes.flatMap(({ x, y, box: [l, b, r, t] }): Vector2[] => [[x + l, y + b], [x + r, y + t]]));
  const at = around(from.length ? [rest[0][0], rest[1][0], rest[0][1], rest[1][1]] : null, sheet, rim);
  const far = boxes.flatMap(({ x, y, box: [l, b, r, t] }) => ([[l, b], [r, b], [r, t], [l, t]] as const).map(corner => {
    const [u, v] = transforms.point(turn, corner);
    return max(...[x + u, y + v].map((n, axis) => Math.abs(n - at.center[axis]) * at.scale / ([width, height][axis] / 2 - 10)));
  }));
  const back = min(64, 2 ** ceil(log2(far.reduce((a, b) => max(a, b), 1))));
  return { boxes, at: gp.view(sheet, at.scale / still(back), at.center) };
}

const swatches = (colors: Tints, wide: number, tall: number) => glass(draw => {
  const count = min(colors.length, 120), step = (wide - 16) / count;
  for (let i = 0; i < count; i++) {
    const fill = instruments.colorHex(colors[floor(i * colors.length / count)]);
    if (fill) draw.rect(8 + i * step, 6, step + (i < count - 1 ? 0.3 : 0), tall - 12, { fill });
  }
});
const bars = (amounts: Numbers, wide: number, tall: number) => glass(draw => {
  const top = max(1, rangeOf(amounts)[1]), count = min(amounts.length, 120), step = (wide - 16) / count;
  let d = "";
  for (let i = 0; i < count; i++) {
    const high = max(1, (tall - 10) * max(0, amounts[floor(i * amounts.length / count)]) / top), x = 8 + i * step;
    d += `M${x.toFixed(2)} ${tall - 5}V${(tall - 5 - high).toFixed(2)}H${(x + step - min(1.4, step * 0.3)).toFixed(2)}V${tall - 5}Z`;
  }
  if (d) draw.path(d, { fill: instruments.mint });
});

function flat({ from, by, drawing, fault }: Partial<Arranged> & { readonly fault?: string }, strength: Strength | null, { veiled, locked, keep }: Pick<Face, "keep"> & { readonly veiled: boolean; readonly locked: boolean }) {
  const still = (back: number) => instruments.travel("back", keep(back, old => old >= back));
  const { boxes, at } = stage(from ?? [], by ?? placeOf({ position: [0, 0] }), still), last = from?.[from.length - 1], note = !last && "—";
  const rod = last && by ? [last.position, vectors.plus(last.position, by.position)].map(([x, y]) => at.at([x, y])) : [];
  const base = (p: Tools, size: Size) => {
    blank(p, size);
    if (from) hairline(p, outlineOf(from), at, sheet);
    if (!from || strength === null || typeof strength === "number") return;
    const rows = new Map(boxes.map(({ y }) => [y, Infinity]));
    for (const { y, box } of boxes) rows.set(y, min(rows.get(y) ?? Infinity, y + box[1]));
    const track = (share: (i: number) => number) => boxes.map(({ x, y, box: [left, , right] }, i) => {
      const [x0, y0] = at.at([x + left, rows.get(y) ?? 0]), long = ((right - left) * at.scale * share(i)).toFixed(2);
      return `M${x0.toFixed(2)} ${(y0 + 4).toFixed(2)}h${long}v2.6h${-long}Z`;
    }).join("");
    if (boxes.length) p.draw.path(track(() => 1), { fill: "#6cc9a750" }), p.draw.path(track(i => clamp(strength[i] ?? 0)), { fill: "#3fae88" });
  };
  return board({ ...sheet, note, fault, sheet: base, picture: drawing && picture([drawing], sheet, at) }, p => {
    if (veiled) p.veil({ ground: instruments.paper });
    if (!last || !by) return;
    for (const [i, dx, dy] of [[0, 15, 0], [1, 0, -15]]) p.line(width - 26, height - 14, width - 26 + dx, height - 14 + dy, instruments.axisInk[i], 2);
    hairline(p, silhouette([posed(last, turned({ ...by, opacity: 1 }))]), at, sheet, { stroke: "#1a2023a0", fill: "#1a202318" });
    p.rod(...rod[0], ...rod[1], 3);
    pin(p, rod[1], { locked });
  }, note ? [] : [instruments.grip(rod[1], !locked && "move")]);
}

function solid(places: Settled, { items, strength, ...change }: Setting & { readonly items: Places }, view: Vector2) {
  const own = placesOf(items), by = bounded(changeOf(change)), shares = sharesOf(strength, own), thing = markerFor(own);
  const far = (n: number) => n > 1.25 ? 2 ** ceil(log2(n)) : 1, [low, high] = rangeOf(shares), top = far(high), lowest = 1 - far(1 - low);
  const steps = Array.from({ length: 13 }, (_, i) => part(by, lowest + (top - lowest) * i / 12));
  const ways = createPoints({ position: vector(3), rotation: vector(3) }, { position: readBuffer(own, "position"), rotation: readBuffer(own, "rotation") });
  const reach = [steps, ways].reduce<Bounds | null>((box, list) => spanOf(box, rowsOf(placesOf(list), [0, 0, 0])), reachOf([thing]));
  return portrait([copied(thing, places, "Origin").copies], view, { box: reach });
}

export default node({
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
  outputs({ shapes: { items }, connected }): { readonly drawing?: Output<Drawing>; readonly items?: Output<Moved> } {
    if (!connected.includes("items")) return {
      drawing: output(drawing(), "All changed items as one drawing."),
      items: output(union(pieces(), array(drawing()), array(placed())) as Kind<Moved>, "The changed items, one by one."),
    };
    if (items.fields?.layers) return { drawing: output(drawing(), "All changed items as one drawing.") };
    const drawn = isDrawn(items), kinds = drawn ? kindsOf(items) : [placed(kindsOf(items))];
    return {
      ...(drawn && { drawing: output(drawing()) }),
      items: output(array(kinds.length > 1 ? union(...kinds) : kinds[0], lengthOf(items)) as Kind<Moved>, "The changed items, one by one."),
    };
  },
  execute({ inputs, shapes, connected, config }): Partial<Pick<Arranged, "drawing" | "items">> | null {
    const { items: given } = inputs;
    if (!given || !ready(inputs, connected)) return null;
    const { items, drawing } = arrange({ ...inputs, items: given, color: colorOf({ inputs, config, connected }) }, isDrawn(shapes.items));
    return !drawing ? { items } : "layers" in given ? { drawing } : { drawing, items };
  },
  preview: ({ inputs, outputs: { items }, config, connected, shapes }) => items && inputs.items && ready(inputs, connected) && !isDrawn(shapes.items)
    ? solid(items as Settled, { ...inputs, items: inputs.items as Places, color: colorOf({ inputs, config, connected }) }, config.view) : null,
  actions: {
    look: lookAround,
    move({ start, connected, dx, dy, settled }) {
      const given = connected.includes("items") ? start.items : specimen();
      if (!given || !dx && !dy || !ready(start, connected)) return {};
      const from = piecesOf(given as Items), { at } = stage(from, changeOf(start)), own = from[from.length - 1]?.position ?? [0, 0], unit = 1 / at.scale;
      const old = start.move, [x, y] = [dx, -dy].map((way, axis) => {
        const half = ([width, height][axis] / 2 - 8) * unit, low = at.center[axis] - half - own[axis];
        return way ? settled(max(low, min(low + 2 * half, old[axis] + way * unit)), unit) : old[axis];
      });
      const move: Vector3 = [x, y, old[2] ?? 0];
      return { move };
    },
  },
  display(context) {
    const { ports, preview, error } = context, veiled = !ports.items.connected, given = veiled ? specimen() : ports.items.value;
    const values = instruments.samples(context, settings), { strength } = values;
    const drawn = veiled || isDrawn(ports.items.shape), list = drawn && given && !("layers" in given) ? given as readonly Item[] : null;
    const made = !given || !drawn || !ready(values, settings.filter(key => ports[key].connected)) ? {} : instruments.attempt(() => arrange({ ...values, items: given }, drawn));
    const told = veiled || !given ? null : "layers" in given ? "Drawing"
      : list ? plural(list.length, list.every(item => "text" in item) ? "text piece" : "drawing") : plural(withoutGaps(given as Places).length, "place");
    const axes = ["X", "Y", "Z"], used = !veiled && drawn ? 2 : 3;
    return [ui.row([
      ui.column([
        ui.ports(ui.readout(told, { width: wide }), { input: "items" }),
        strength === null || typeof strength === "number" ? ui.number("strength", { format: "percentage", span: [0, 1] })
          : ui.ports(ui.fixed(wide, 28, bars(strength.map(share => share ?? 0), wide, 28)), { input: "strength" }),
        ui.vector("move", axes, { step: 1, used }),
        ui.vector("rotation", axes, { unit: "°", step: 1, from: typeof values.rotation === "number" ? [0, 0, values.rotation] : [] }),
        ui.vector("scale", axes, { step: 0.01, used }),
        ui.ports(several(values.color) ? ui.fixed(wide, 28, swatches(values.color, wide, 28)) : instruments.colorField(context, "color", { width: wide }), { input: "color" }),
        ui.number("opacity", { format: "percentage", min: 0, max: 1, span: [0, 1] }),
      ]),
      instruments.mount(drawn ? flat(made, strength, { veiled, locked: ports.move.connected, keep: context.keep }) : solidScreen(preview, { error }),
        {}, ports.items.shape?.fields?.layers ? { drawing: height / 2 } : drawn ? { drawing: (height - instruments.jack) / 2, items: (height + instruments.jack) / 2 } : { items: height / 2 }),
    ], { gap: "section", align: "start" })];
  },
});
