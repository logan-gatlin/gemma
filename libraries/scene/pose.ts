import { array, color, gp, input, node, number, output, points, struct, transforms, union, vector, type Gappy, type Bounds, type Color, type Filled, type Kind, type Output, type Drawing as Draw, type Sets, type Size, type Transform, type ValueOf, type Vector2, type Vector3, optional, typeOf } from "@gemma/core";
import { column, field, moved as drag, plate, readout, row, steady, travel } from "@gemma/ui";
import { clamp, lengthOf, memo, mustMatch, plural, rangeOf, raw, spaces, vectors } from "@gemma/core/internal.ts";
import { fromRecord, isColumn, type Column } from "@gemma/graphics/pass.ts";
import { columnOf } from "./internal.ts";
import { assemble, bounds, drawing, pieces, silhouette, specimen } from "@gemma/graphics";
import { around, blank, hairline, handle, picture, plot, sheen, toneFor } from "@gemma/graphics/board.ts";
import { boxOf, frozen, mapped, stacked, type Drawing } from "@gemma/graphics/drawing.ts";
import { preview } from "./copies-screen.ts";
import { copied, formsOf, isDrawn, piece, reachOf } from "./copies.ts";
import { markerFor, markerIn } from "./marker.ts";
import { spread } from "./moved.ts";
import { viewSetting } from "./orbit.ts";
import { middlesOf } from "./dots.ts";
import { bounded, drawnAt, part, placeOf, placesOf, spotsShape, whole, withoutGaps, type Change, type Colored, type Places, type Settled } from "./places.ts";
import { height, onlyAsDots, portrait, width } from "./portrait.ts";
import { picked, posed as posedAt, sharesOf, type Strength } from "./posed.ts";
import { rowsOf, spanOf } from "./recipe.ts";
import { bars, barsOf, strip } from "./strip.ts";

type Piece = ValueOf<typeof piece>;
type Item = Drawing | Piece;
type Items = Gappy<Drawing | readonly Item[]>;
type Tints = readonly (Color | null)[];
type Turned = Change & { readonly transform: Transform<3> };
interface Look { readonly move: Vector2 | Vector3; readonly rotation: number | Vector3; readonly scale: number | Vector2 | Vector3; readonly color?: Color | Tints | null; readonly opacity: number }
type Listed = Exclude<Strength, Column>;
interface Setting<T, S = Listed> extends Look { readonly strength: S; readonly items: T }
type Moved = Settled | readonly (Item | null)[];
interface Arranged { readonly items: Moved; readonly drawing: Drawing; readonly from: readonly Piece[]; readonly by: Colored }
interface Known { key: string | null; drawing: Drawing | null; piece: Piece | null; made: Piece | null }
const { ceil, log2, max, min } = Math;
const wide = 254, brief = 10_000, sheet = { width, height };
const settings = ["strength", "move", "rotation", "scale", "color", "opacity"] as const;

const drawingsOf = (given: Items) => ("layers" in given ? [given] : given) as readonly (Item | null)[];
const broad = (kind?: Kind) => !kind || kind.type === "any" || !isDrawn(kind) && formsOf(kind).some(item => item.type === "any" || item.fields?.layers || item.fields?.drawing);
function drawnValue(kind: Kind | undefined, items: unknown) {
  const one = Array.isArray(items) ? items.find(item => item != null) : items;
  if (one == null) return !kind || broad(kind) || isDrawn(kind);
  return typeof one === "object" && ("layers" in one || "drawing" in one);
}
const several = (tint?: Color | Tints | null): tint is Tints => Array.isArray(tint) && typeof tint[0] !== "number";
const changeOf = ({ move, rotation, scale, color, opacity }: Look): Colored => {
  const change = placeOf({ position: move, rotation, scale, color: several(color) ? null : color, opacity });
  return several(color) ? { ...change, colors: color.map(color => placeOf({ position: [0, 0], color }).color) } : change;
};
const ready = <T extends { readonly [K in typeof settings[number]]: unknown }>(values: T, connected: readonly string[]): values is Filled<T, "strength" | "move" | "rotation" | "scale" | "opacity"> =>
  settings.every(key => values[key] !== null || key === "color" && !connected.includes(key));
const placed = (kinds: readonly Kind[] = []) => struct({ ...Object.assign({}, ...kinds.map(kind => kind.fields)), ...whole }, "place");

const centered = memo((item: Drawing): Piece => {
  const [left, bottom, right, top] = bounds(item) ?? [0, 0, 0, 0], position: Vector2 = [(left + right) / 2, (bottom + top) / 2];
  return { position, drawing: mapped(item, [1, 0, 0, 1, -position[0], -position[1]]) };
});
const piecesOf = memo((given: Items) => drawingsOf(given).map(item => !item || "drawing" in item ? item : centered(item)));
const turned = (change: Change): Turned => ({ ...change, transform: transforms.from({ rotation: change.rotation, scale: change.scale }) });
const drawnBy = (drawing: Drawing, { transform, color, opacity }: Turned) => ({ ...drawing, layers: drawnAt(drawing, transform, color, opacity) });
const posed = (piece: Piece, change: Turned, drawing: Drawing = drawnBy(piece.drawing, change)): Piece => ({ ...piece, position: vectors.plus(piece.position, change.position), drawing });
const poses = memo((): Known => ({ key: null, drawing: null, piece: null, made: null }));
function poseOf(piece: Piece, change: Turned & { readonly key: string }): Piece {
  const known = poses(piece.drawing), kept = known.key === change.key ? known.drawing : null, drawing = kept ?? frozen(drawnBy(piece.drawing, change));
  if (kept && known.piece === piece && known.made) return known.made;
  const made = frozen(posed(piece, change, drawing));
  Object.assign(known, { key: change.key, drawing, piece, made });
  return made;
}

function changing({ strength, ...change }: Look & { readonly strength: Strength }, list: { readonly length: number }) {
  const by = bounded(changeOf(change));
  if (typeof strength !== "number") mustMatch(["Strength", "Items"], strength, list);
  if (by.colors) mustMatch(["Color", "Items"], by.colors, list);
  return by;
}
function arrange({ items, strength, ...change }: Setting<Items>): Arranged {
  const list = drawingsOf(items), by = changing({ ...change, strength }, list), shares = typeof strength === "number" ? list.map(() => strength) : strength;
  const parts = new Map<string | number, Turned & { readonly key: string }>(), { colors, ...rest } = by, all = JSON.stringify(rest);
  const partAt = (share: number, color = by.color) => {
    const key = colors ? `${share} ${color}` : share;
    let made = parts.get(key);
    if (!made) parts.set(key, made = { ...turned(part({ ...rest, color }, share)), key: all + key });
    return made;
  };
  const from = piecesOf(items), to = from.map((piece, i, _, share = shares[i]) => piece && share ? poseOf(piece, partAt(share, colors?.[i])) : piece);
  const changed = to.map((piece, i) => {
    const item = list[i];
    return !item || "drawing" in item || !piece ? piece : { ...item, ...assemble([piece]) };
  });
  return { by, from: stacked([from]), drawing: assemble(stacked([to])), items: changed };
}

const boxAround = (points: readonly Vector2[]) => [0, 1].map(axis => rangeOf(points.map(p => p[axis])));

const outlineOf = memo(silhouette);
const boxesOf = memo((from: readonly Piece[]) => from.map(({ position: [x, y], drawing }) => ({ x, y, box: boxOf(drawing) })));

const rim = 34;
function stage(from: readonly Piece[], by: Change) {
  const boxes = boxesOf(from), turn = transforms.from(by), rest = boxAround(boxes.flatMap(({ x, y, box: [l, b, r, t] }): Vector2[] => [[x + l, y + b], [x + r, y + t]]));
  const at = around(from.length ? [rest[0][0], rest[1][0], rest[0][1], rest[1][1]] : null, sheet, rim);
  const far = boxes.flatMap(({ x, y, box: [l, b, r, t] }) => ([[l, b], [r, b], [r, t], [l, t]] as const).map(corner => {
    const [u, v] = spaces.point(turn, corner);
    return max(...[x + u, y + v].map((n, axis) => Math.abs(n - at.center[axis]) * at.scale / ([width, height][axis] / 2 - 10)));
  }));
  const back = min(64, 2 ** ceil(log2(far.reduce((a, b) => max(a, b), 1))));
  return { boxes, at: gp.view(sheet, at.scale / travel("back", steady(back, old => old >= back)), at.center) };
}

function flat({ from, by, drawing, fault }: Partial<Arranged> & { readonly fault?: string }, strength: Listed | null, veiled: boolean, initial: Look["move"] | null) {
  const { boxes, at } = stage(from ?? [], by ?? placeOf({ position: [0, 0] })), last = from?.[from.length - 1], tone = toneFor(drawing);
  const base = (p: { draw: Draw }, size: Size) => {
    blank(p, size, tone);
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
  return plot({ ...sheet, sheet: base, picture: drawing && picture([drawing], sheet, at), lines: p => {
    if (last && by) hairline(p, silhouette([posed(last, turned({ ...by, opacity: 1 }))]), at, sheet, { stroke: "#1a2023a0", fill: "#1a202318" });
  } }, p => {
    if (!last || !by) return void p.show(fault ?? null, 10, 0, width - 20, height, { color: "fault" });
    if (veiled) p.rect(0, 0, width, height, gp.fade(sheen(tone), 0.6));
    p.path([[width - 26, height - 14], [width - 11, height - 14]], { stroke: "x", width: 2 });
    p.path([[width - 26, height - 14], [width - 26, height - 29]], { stroke: "y", width: 2 });
    const [a, b] = [last.position, vectors.plus(last.position, by.position)].map(([x, y]) => at.at([x, y]));
    const onDrag: Sets = { move: ({ dx, dy }) => {
      if (!dx && !dy) return initial;
      const move = [dx, -dy].map((delta, i) => {
        const half = ([width, height][i] / 2 - 8) / at.scale, center = at.center[i] - last.position[i];
        return drag(by.position[i], delta, 1 / at.scale, { min: center - half, max: center + half });
      });
      return [...move, by.position[2]];
    } };
    p.path([a, b], { stroke: "steel", width: 3 });
    handle(p, b, { onDrag });
  });
}

function solid(places: Settled, { items, strength, ...change }: Setting<Places, Strength>, view: Vector2) {
  if (onlyAsDots(places)) return portrait([places], view);
  const own = placesOf(items), onCard = isColumn(strength) || isColumn(columnOf(own, "position")), thing = onCard ? markerIn(middlesOf(own), own.length) : markerFor(own), { copies } = copied(thing, places, "Origin");
  if (onCard) return portrait([copies], view);
  const by = bounded(changeOf(change)), far = (n: number) => n > 1.25 ? 2 ** ceil(log2(n)) : 1, [low, high] = spread(sharesOf(strength)), top = far(high), lowest = 1 - far(1 - low);
  const steps = Array.from({ length: 13 }, (_, i) => part(by, lowest + (top - lowest) * i / 12));
  const ways = fromRecord(points({ position: vector(3), rotation: vector(3) }), { length: own.length, position: columnOf(own, "position"), rotation: columnOf(own, "rotation") });
  const reach = [steps, ways].reduce<Bounds | null>((box, list) => spanOf(box, rowsOf(placesOf(list), [0, 0, 0])), reachOf([thing]));
  return portrait([copies], view, { box: reach });
}

export default node({
  name: "Pose",
  description: "Move, turn, scale and tint each item by a strength of its own. Use Shared Pivot to turn or scale them together",
  tags: ["letters", "text", "lines", "kinetic", "title", "reveal", "words", "drawing", "per element", "copies", "places", "transform", "typography",
    "move", "shift", "offset", "rotate", "scale", "tint", "color", "opacity", "fade", "stagger", "falloff", "wave", "animation", "2d", "3d", "turn", "alternate", "every other"],
  accent: "#8fd0c0",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round">
    <path d="M2 10.5H7V15.5H2Z"/><path d="M11.4 2 16 5.2 12.8 9.8 8.2 6.6Z" fill="currentColor"/><path d="M9.5 13.5h6M13.2 11.2l2.3 2.3-2.3 2.3" stroke-linecap="round"/>
  </svg>`,
  settings: { view: viewSetting },
  inputs: {
    items: input(union(drawing(), array(union(drawing(), piece)), spotsShape), null, "The drawings, text pieces or places to change."),
    strength: input(union(number({ span: [0, 1], unit: "%" }), array(number({ span: [0, 1], unit: "%" }))), 1, "How much of the change each item gets, from 0 to 1."),
    move: input(union(vector(2), vector(3)), [0, 0, 0], "How far the items move."),
    rotation: input(union(number({ unit: "°" }), vector(3, { unit: "°" })), [0, 0, 0], "How far each item is turned, in degrees."),
    scale: input(union(number({ step: 0.01 }), vector(2, { step: 0.01 }), vector(3, { step: 0.01 })), [1, 1, 1], "How large each item is, where 1 is unchanged."),
    color: input(optional(union(color(), array(color()))), null, "The color the items take on, or a color for each."),
    opacity: input(number({ min: 0, max: 1, span: [0, 1], unit: "%" }), 1, "How solid the items are, from 0 for clear to 1."),
  },
  outputs(): { readonly drawing?: Output<Drawing>; readonly items?: Output<Moved> } {
    const items = typeOf<Kind>("items");
    if (!items || broad(items)) return {
      drawing: output(drawing(), "All changed items as one drawing."),
      items: output(union(pieces(), array(drawing()), array(placed())) as Kind<Moved>, "The changed items, one by one."),
    };
    if (items.fields?.layers) return { drawing: output(drawing(), "All changed items as one drawing.") };
    const drawn = isDrawn(items), kinds = drawn ? formsOf(items) : [placed(formsOf(items))];
    return {
      ...(drawn && { drawing: output(drawing()) }),
      items: output(array(kinds.length > 1 ? union(...kinds) : kinds[0], lengthOf(items)) as Kind<Moved>, "The changed items, one by one."),
    };
  },
  execute(given) {
    const { items, move, rotation, scale, color, opacity } = given, change = { move, rotation, scale, color, opacity }, kind = typeOf<Kind>("items");
    if (drawnValue(kind, items)) {
      const values = { ...change, strength: given.strength };
      if (!items || !ready(values, settings)) return null;
      const { drawing, items: made } = arrange({ ...values, items: items as Items });
      return { drawing, ...!kind?.fields?.layers && { items: "layers" in items ? null : made }, strip: false, picture: null };
    }
    const weights = typeOf("strength")?.items && raw<Column>("strength")?.data, values = { ...change, strength: isColumn(weights) ? weights : given.strength };
    if (!items || !ready(values, settings)) return null;
    const setting = { ...values, items: items as Places }, { strength } = values, list = placesOf(setting.items), made = posedAt(list, changing(values, list), strength);
    return {
      drawing: null, items: made, strip: typeof strength !== "number" && (() => barsOf(isColumn(strength) ? picked(strength, bars) : strength)),
      picture: ({ view }) => solid(made, setting, view),
    };
  },
  display(given, { picture, strip: shown, error }) {
    const { items, color } = given, kind = typeOf<Kind>("items"), drawn = drawnValue(kind, items), many = !drawn && shown !== false && !!typeOf("strength")?.items, single = kind?.fields?.layers;
    const strength = many ? null : given.strength, lost = many && !shown && error ? given.strength : null;
    const meter = many ? shown || barsOf(Array.isArray(lost) && lost.length <= brief ? lost : []) : Array.isArray(strength) ? barsOf(strength) : null;
    const input = kind ? items : specimen(), list = drawn && input && !("layers" in input) ? drawingsOf(input as Items) : null;
    const told = !kind || !input ? null : "layers" in input ? "Drawing"
      : list ? plural(list.length, list.every(item => !item || "text" in item) ? "text piece" : "drawing") : plural(withoutGaps(input as Places).length, "place");
    let made: Partial<Arranged> & { fault?: string } = {};
    if (drawn && input && ready(given, settings.filter(key => typeOf(key)))) {
      try { made = arrange({ ...given, items: input as Items }); } catch (e) { made = { fault: String(e) }; }
    }
    const view = drawn ? flat(made, strength, !kind, given.move) : preview(picture, false, error);
    if (drawn) view.ports({ output: "drawing", at: single ? 0.5 : 0.4 });
    if (!single) view.ports({ output: "items", at: drawn ? 0.6 : 0.5 });
    const vector = (name: "move" | "scale", step: number) => kind && drawn && Array.isArray(given[name]) && given[name].length > 2
      ? row(...["X", "Y"].map((label, i) => field(name + "." + i, { label, step }).width((wide - 7) / 2))).height(40).ports({ input: name })
      : field(name, { step });
    return plate(row(
      column(
        readout(told, { color: "cable" }).width(wide).ports({ input: "items" }),
        meter ? strip(wide, meter).ports({ input: "strength" }) : field("strength"),
        vector("move", 1), field("rotation", { step: 1 }), vector("scale", 0.01),
        several(color) ? strip(wide, barsOf(color)).ports({ input: "color" }) : field("color"), field("opacity"),
      ), view,
    ));
  },
});
