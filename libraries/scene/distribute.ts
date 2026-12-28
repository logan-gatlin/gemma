import { dense, any, array, choice, gp, input, node, number, output, points, transforms, union, vector, type Drawing, type Gappy, type Kind, type Pull, type Sets, type Vector2, type Vector3, setting, optional, typeOf } from "@gemma/core";
import { memo, plural, rangeOf, vectors, kindsOf, spaces } from "@gemma/core/internal.ts";
import { bounds, drawing, path } from "@gemma/graphics";
import { canvas, column, field, moved, plate, readout, row } from "@gemma/ui";
import { fitBoard, handle, outline, pitch, plot, scaleFor, scaleHeight, squareRule, view } from "@gemma/graphics/board.ts";
import { copied, reachOf, type Solid } from "./copies.ts";
import { preview } from "./copies-screen.ts";
import { arrange, fields, gap, layouts, limit, lineOf, originOf, planeNames, sized, total, type Layout, type Plane, type Setting } from "./layouts.ts";
import { marker } from "./marker.ts";
import { viewSetting } from "./orbit.ts";
import { height, portrait, width } from "./portrait.ts";
import { areasOf, isFlat, solidsOf, type Guide } from "./scatter.ts";
import { geometry, materials, objects, objectShape } from "./shapes.ts";
import { around } from "./surface.ts";
import type { Listed } from "./places.ts";
import type { Drawing as Drawn } from "@gemma/graphics/drawing.ts";
import type { Path } from "@gemma/graphics/knots.ts";

type Extent = readonly Vector2[];
interface Spots { readonly count: number; readonly x: Float64Array; readonly y: Float64Array }
const { abs, atan2, floor, hypot, max, min, PI, round, sqrt } = Math;
const paper = { width, height: height - scaleHeight }, accent = "#8fd0c0", ink = "#2b6a5e";
const keys = ["count", "rows", "spacing", "radius", "rotation", "position", "seed"] as const;
const axisLetters = { Wall: ["X", "Y"], Floor: ["X", "Z"] };

const flatten = { Wall: ([x, y]: Vector3): Vector2 => [x, y], Floor: ([x, , z]: Vector3): Vector2 => [x, -z] };
const spin = (degrees: number, v: Vector2) => spaces.direction(transforms.from({ rotation: degrees }), v);

function spotsOf(places: ReturnType<typeof arrange>, plane: Plane): Spots {
  const from = places?.position ?? [], count = from.length / 3, [axis, sign] = plane === "Floor" ? [2, -1] : [1, 1];
  const [x, y] = [new Float64Array(count), new Float64Array(count)];
  for (let i = 0; i < count; i++) x[i] = from[3 * i], y[i] = sign * from[3 * i + axis];
  return { count, x, y };
}

const extentOf = ({ count, x, y }: Spots): Extent => count ? [x, y].map(rangeOf) : [[0, 0], [0, 0]];

const roomFor = (spare: number) => [paper.width, paper.height].map(n => (n / 2 - 12 - spare) / pitch), least = (spare: number) => (18 + spare) / pitch;

function scaled(chosen: number | null, extent: Extent | null, wired: boolean) {
  if (wired || !extent) return fitBoard(paper, extent && [extent[0][0], extent[1][0], extent[0][1], extent[1][1]], chosen);
  const room = roomFor(0), size = max(...extent.map(([low, high]) => high - low));
  const need = max(...extent.flatMap((range, axis) => range.map(n => abs(n) / room[axis])));
  return { ...paper, ...scaleFor(chosen ?? 100, need, size ? size / least(0) : undefined) };
}

const steps = (n: number) => max(0, floor(n) - 1) / 2;
function armOf(kind: Layout, { count, rows, items, spacing, radius, rotation }: Pick<Setting, "count" | "rows" | "items" | "spacing" | "radius" | "rotation">) {
  if (kind === "Ring") return floor(count) > 0 ? spin(rotation, [radius, 0]) : null;
  if (!(total(kind, { count, rows, items }) > 1)) return null;
  return spin(rotation, [steps(count) * gap(spacing, 0), kind === "Grid" ? -steps(rows) * gap(spacing, 1) : 0]);
}

function grips(now: Setting & { layout: Layout }, square: number, middle: Vector2, arm: Vector2 | null) {
  const { plane, layout, rotation } = now, unit = square / pitch, locked = !!typeOf("rotation");
  const boxOf = (settings: typeof now) => extentOf(spotsOf(arrange({ ...settings, position: [0, 0, 0] }), plane));
  const [full, room] = [0, 1].map(spare => roomFor(spare).map(n => n * square));
  const move: Sets = { position: ({ dx, dy }) => {
    if (!dx && !dy) return now.position;
    const box = boxOf(now), position: [number, number, number] = [...originOf(now.position, plane)];
    const [x, y] = middle.map((n, axis) => {
      const delta = axis ? -dy : dx;
      if (!delta) return n;
      const [low, high] = box[axis], limited = (min: number, max: number) => moved(n, delta, unit, { min, max });
      if (high - low < 2 * room[axis]) return limited(-room[axis] - low, room[axis] - high);
      return high - low > 2 * full[axis] ? limited(-room[axis], room[axis]) : n;
    });
    position[0] = x;
    position[plane === "Floor" ? 2 : 1] = plane === "Floor" ? -y : y;
    return position;
  } };
  let near = rotation;
  const change = memo(({ dx, dy }: Pull) => {
    const next: { spacing?: Vector2; radius?: number; rotation?: number } = {};
    if (!arm || !dx && !dy) return now;
    const to = arm.map((n, axis) => {
      const most = room[axis] - abs(middle[axis]), next = n + (axis ? -dy : dx) * unit;
      return most > 0 ? max(-most, min(most, next)) : next;
    });
    const [columns, rows] = [steps(now.count), steps(now.rows)];
    if (layout === "Grid") {
      const [x, y] = spin(-rotation, [to[0], to[1]]);
      next.spacing = [columns ? x / columns : gap(now.spacing, 0), rows ? -y / rows : gap(now.spacing, 1)];
    } else {
      const length = layout === "Ring" ? now.radius : gap(now.spacing, 0), sign = length < 0 ? -1 : 1;
      if (!locked && (to[0] || to[1])) {
        const angle = atan2(sign * to[1], sign * to[0]) * 180 / PI;
        near = angle + 360 * round((near - angle) / 360);
        next.rotation = moved(rotation, near - rotation, 1, { stops: 45 });
      }
      const [along] = spin(-(next.rotation ?? rotation), [to[0], to[1]]);
      if (layout === "Ring") next.radius = along;
      else next.spacing = [along / columns, gap(now.spacing, 1)];
    }
    const box = boxOf({ ...now, ...next }), size = max(...box.map(([low, high]) => high - low));
    const most = min(...box.flatMap(([low, high], axis) => [low < 0 ? (room[axis] + middle[axis]) / -low : 1, high > 0 ? (room[axis] - middle[axis]) / high : 1]));
    const smallest = size ? least(2) * square / size : 0;
    if (most < smallest) return {};
    const fit = max(min(1, most), smallest), fine = (n: number, count: number) => {
      const step = unit / max(1, count);
      return moved(0, n * fit / step, step);
    };
    const [across, down] = next.spacing ?? [0, 0];
    if (next.radius !== undefined) next.radius = fine(next.radius, 1);
    else next.spacing = [columns ? fine(across, columns) : across, layout === "Grid" && rows ? fine(down, rows) : down];
    return next;
  });
  const pull: Sets = {
    ...layout === "Ring" ? { radius: p => change(p).radius } : { spacing: p => change(p).spacing },
    ...layout !== "Grid" && { rotation: p => change(p).rotation },
  };
  return { move, pull };
}

const inside = (x: number, y: number) => x > -10 && x < paper.width + 10 && y > -10 && y < paper.height + 10;
function squares({ count, x, y }: Spots, size: number) {
  const at = (n: number) => (n - size / 2).toFixed(1), square = `h${size}v${size}h${-size}Z`, list: string[] = [];
  for (let i = 0; i < count; i++) if (inside(x[i], y[i])) list.push(`M${at(x[i])} ${at(y[i])}${square}`);
  return list;
}
function runs({ count, x, y }: Spots) {
  const { width, height } = paper, marks = new Uint8Array(width * height), list: string[] = [];
  for (let i = 0; i < count; i++) {
    const [left, top] = [round(x[i]) - 1, round(y[i]) - 1];
    for (let v = max(0, top); v < min(height, top + 3); v++) for (let u = max(0, left); u < min(width, left + 3); u++) marks[v * width + u] = 1;
  }
  for (let v = 0; v < height; v++) for (let u = 0, from = 0; u < width; u++) {
    if (!marks[v * width + u]) continue;
    for (from = u; u < width && marks[v * width + u];) u++;
    list.push(`M${from} ${v}h${u - from}v1.3h${from - u}Z`);
  }
  return list;
}

function studs({ draw }: { draw: Drawing }, spots: Spots, tipOf: (i: number) => Vector2, gap: number) {
  const { count, x: across, y: down } = spots;
  if (!count) return 0;
  let near = gap || Infinity;
  if (!gap) for (let i = 1; i < count; i++) near = min(near, hypot(across[i] - across[i - 1], down[i] - down[i - 1]) || near);
  if (count > 400) {
    const list = count > 10_000 ? runs(spots) : squares(spots, near > 3 ? 2 : 1.4);
    for (let i = 0; i < list.length; i += 1600) draw.path(list.slice(i, i + 1600).join(""), { fill: ink, nonzero: true });
    return 1;
  }
  const r = max(1.4, min(4.6, near * 0.21)), at = (x: number, y: number) => gp.point([x, y]);
  let bodies = "";
  across.forEach((x, i) => {
    const y = down[i];
    if (!inside(x, y)) return;
    const [u, v] = tipOf(i), length = hypot(u, v), reach = r * (1 + 0.95 * length);
    if (length < 0.1) return void (bodies += gp.oval([x, y], r));
    const [cos, sin] = [r / reach, Math.sqrt(1 - (r / reach) ** 2)], [a, b] = [u / length, v / length];
    const side = (sign: number) => at(x + r * (a * cos - sign * b * sin), y + r * (b * cos + sign * a * sin));
    bodies += `M${at(x + a * reach, y + b * reach)}L${side(1)}A${r} ${r} 0 1 1 ${side(-1)}Z`;
  });
  draw.path(bodies, { fill: ink });
  if (r > 3) draw.path(bodies, { stroke: "#ffffffb0", strokeWidth: 0.8 });
  return r;
}

const guidedBy = choice("Path", "Scatter"), isGuided = (layout: Layout) => layout === "Path" || layout === "Scatter";
const isSolid = (kind: Kind): boolean => !!(kind.mesh || kind.fields?.geometry || kind.items && kindsOf(kind.items).every(isSolid));
const isShape = ({ mesh, fields }: Kind) => !!(mesh || fields?.geometry || fields?.contours || fields?.layers);
const isLone = (kind?: Kind) => kindsOf(kind).some(one => isShape(one) || one.type === "array" && one.length === 1 && kindsOf(one.items).some(isShape));
function laidOut(layout: Layout, guide?: Guide | null): Layout {
  const kind = typeOf("guide");
  if (!kind || isGuided(layout)) return layout;
  return kindsOf(kind).every(isSolid) || guide && !isFlat(guide) ? "Scatter" : "Path";
}
const filled = (given?: Gappy<Path> | Gappy<Drawn> | Exclude<Guide, Path | Drawn> | null) => given && ("layers" in given || "contours" in given) ? dense(given) : given;
const shapes = union(path(), drawing(), geometry, objectShape, array(objectShape));

function covered(solids: NonNullable<ReturnType<typeof solidsOf>>, places: Listed | null, view: Vector2) {
  const things = solids.map(({ mesh, placement }): Solid => objects.from({ geometry: mesh, placement, material: materials.from({ tint: [0.13, 0.27, 0.26, 1] }) })), box = reachOf(things);
  if (!places || !box) return null;
  const size = min(0.08, 1.6 / sqrt(max(1, places.length))) * max(...box.map(([low, high]) => high - low));
  const marks: Solid[] = places.length ? [{ ...copied(marker(size), places, "Origin").copies, material: materials.from({ tint: [0.6, 1, 0.85, 1] }) }] : [];
  return portrait([...things, ...marks], view);
}

export default node({
  name: "Distribute",
  description: "Places on a line, a ring, a grid or a path, or all over a shape, as many as you say or one for each item of a list",
  tags: ["ring", "grid", "cloner", "copies", "clone", "array", "scatter", "repeat", "layout", "line", "seed", "circle", "radial", "path", "random",
    "sprinkle", "surface", "area", "fill", "mesh", "position", "order", "index", "elements", "items", "list", "wall", "gallery", "2d", "3d",
    "distribute points on faces"],
  accent,
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round">
    <circle cx="9" cy="9" r="6" stroke-opacity=".45"/><g fill="currentColor" stroke="none"><circle cx="15" cy="9" r="2.1"/><circle cx="9" cy="3" r="2.1"/><circle cx="3" cy="9" r="2.1"/><circle cx="9" cy="15" r="2.1"/></g>
  </svg>`,
  settings: {
    layout: setting(choice(...layouts), "Grid"),
    plane: setting(choice(...planeNames), "Wall"),
    turn: setting(choice("Follow", "Upright"), "Follow"),
    square: setting(number(), null, "", { check: squareRule }),
    view: viewSetting,
  },
  inputs({ layout: chosen }) {
    const layout = laidOut(chosen), guided = isGuided(layout);
    return {
      guide: input(guided ? shapes : optional(shapes), null, "The path to follow, or the shape to fill."),
      items: input(optional(array(any())), null, "Makes one place for each item of this list, instead of a set number."),
      ...(layout === "Grid" || typeOf("items") === undefined) && { count: input(number({ min: 0, step: 1 }), 5, "How many places there are, or how many in each row of a grid.", { label: layout === "Grid" ? "Columns" : "Count" }) },
      ...layout === "Grid" && typeOf("items") === undefined && { rows: input(number({ min: 0, step: 1 }), 5, "How many rows the grid has.") },
      ...layout === "Ring" && { radius: input(number(), 200, "How large the ring is.") },
      ...!guided && { rotation: input(number({ unit: "°" }), 0, "How far the whole pattern is turned, in degrees.") },
      ...["Line", "Grid"].includes(layout) && { spacing: input(union(number(), vector(2)), [120, 120], "How far apart the places are.") },
      ...!guided && { position: input(union(vector(2), vector(3)), [0, 0, 0], "Where the middle of the pattern lies.") },
      ...layout === "Scatter" && { seed: input(number({ step: 1 }), 0, "Each number gives a different random pattern.") },
    };
  },
  outputs(config) {
    const layout = laidOut(config.layout), known = !isGuided(layout) && ["items", "count", "rows"].every(key => typeOf(key) === undefined);
    const count = known ? total(layout, config) : Infinity;
    return { places: output(points(fields, "place", count > limit ? undefined : count), "The places in order.") };
  },
  execute({ layout: chosen, guide: given, ...others }) {
    if (isLone(typeOf("items"))) throw "Connect this to Guide";
    const guide = filled(given), layout = laidOut(chosen, guide);
    return {
      places: arrange({ ...others, layout, guide }),
      picture: ({ view }, { places }) => {
        const solids = layout === "Scatter" && guide && solidsOf(guide);
        return solids ? covered(solids, places, view) : null;
      },
    };
  },
  display(given, { picture, error, places: made }) {
    const { plane, turn, items, count: columns, rows, spacing, radius, rotation, position, seed } = given, wired = typeOf("guide");
    const guide = filled(given.guide), layout = laidOut(given.layout, guide);
    const grid = layout === "Grid", guided = isGuided(layout), scattered = layout === "Scatter", listed = !!typeOf("items");
    const own = {
      count: columns ?? 0, rows: rows ?? 0, spacing: spacing ?? 0, radius: radius ?? 0, rotation: rotation ?? 0,
      position: position ?? [0, 0, 0] as const, seed: seed ?? 0, items: items ?? undefined,
    };
    const values = made ? { ...own, ...sized(layout, own), layout, plane, turn } : null;
    const solid = scattered && (guide ? !!solidsOf(guide) : wired && kindsOf(wired).every(isSolid));
    const flat = flatten[plane], places = spotsOf(solid ? null : made ?? null, plane), { count } = places;
    const box = guide && isFlat(guide) ? bounds(guide) : null, sides: Extent | null = box && [[box[0], box[2]], [box[1], box[3]]];
    const extent = around([sides, count ? extentOf(places) : null]);
    const sheet = scaled(given.square, extent, !guided && keys.some(key => typeOf(key))), at = view(sheet);
    const [wide, , , tall, left, top] = at.matrix;
    const shown = { count, x: places.x.map(n => left + n * wide), y: places.y.map(n => top + n * tall) }, spot = (i: number): Vector2 => [shown.x[i], shown.y[i]];

    const pins: { at: Vector2; onDrag: Sets; cross?: boolean; from?: Vector2 }[] = [];
    if (!guided && values) {
      const middle = flat(originOf(values.position, plane)), center = at.at(middle), arm = armOf(layout, values);
      const { move, pull } = grips(values, sheet.square, middle, arm);
      pins.push({ at: center, onDrag: move, cross: true });
      if (arm) {
        const end = at.at(vectors.plus(middle, arm)), delta = vectors.minus(end, center);
        const apart = hypot(...delta) < 22 ? vectors.plus(center, vectors.unit(delta) ?? [1, 0], 22) : null;
        pins.push({ at: apart ?? end, from: apart ? end : undefined, onDrag: pull });
      }
    }

    const note = guide && made && !count && (items?.length ?? columns ?? 0) >= 1 && (scattered ? "The area is 0" : "The path has no length");
    const face = solid ? preview(picture, false, error) : plot({ ...sheet, lines: p => {
      if (!made || note) return;
      const { draw } = p;
      if (guide && isFlat(guide)) for (const path of scattered ? areasOf(guide) : [lineOf(guide)]) outline(p, path, at, paper, accent);
      const turns = made?.rotation ?? [], ahead: Vector3 = plane === "Floor" ? [0, 0, 1] : [0, 1, 0];
      const r = studs(p, shown, i => {
        const [u, v] = flat(spaces.direction(transforms.from({ rotation: [turns[3 * i], turns[3 * i + 1], turns[3 * i + 2]] }), ahead));
        return [u, -v];
      }, scattered ? 0.8 * sqrt(extentOf(shown).reduce((area, [low, high]) => area * (high - low), 1 / count)) : 0);
      if (scattered) return;
      const [a, b] = [spot(0), spot(1)], far = count > 1 ? hypot(b[0] - a[0], b[1] - a[1]) : 0, from = (layout === "Ring" ? 6.5 : r) + 1.5, to = far - r - 2;
      if (to - from > (guided ? 14 : 5) && inside(...a)) {
        const [u, v] = [(b[0] - a[0]) / far, (b[1] - a[1]) / far];
        const beside = (along: number, across: number): Vector2 => [a[0] + u * along - v * across, a[1] + v * along + u * across];
        draw.line(...beside(from, 0), ...beside(to, 0), { color: "#272c2f", width: 1.3 });
        draw.path(gp.trail([beside(to - 4, 3.2), beside(to, 0), beside(to - 4, -3.2)]), { stroke: "#272c2f", strokeWidth: 1.3 });
      }
      const center = extentOf(shown).map(([low, high]) => (low + high) / 2), written: (readonly [number, number, number])[] = [];
      const label = (i: number) => {
        const [x, y] = spot(i), text = String(i), wide = 3.6 * text.length, away = 2 * r + 9;
        const first = hypot(x - center[0], y - center[1]) > 1 ? atan2(y - center[1], x - center[0]) : PI;
        const spots = [0, 1, -1, 2, -2, 3, -3, 4].map((turn): Vector2 => {
          const angle = first + turn * PI / 4;
          return [x + (away + wide - 6) * Math.cos(angle), y + away * Math.sin(angle)];
        });
        const clear = ([u, v]: Vector2) => u > wide + 5 && u < paper.width - wide - 5 && v > 10 && v < paper.height - 9 &&
          !pins.some(({ at }) => abs(at[0] - u) < wide + 8 && abs(at[1] - v) < 13) &&
          !written.some(([x, y, half]) => abs(x - u) < wide + half + 6 && abs(y - v) < 14) &&
          !(count < 400 && shown.x.some((x, i) => abs(x - u) < wide + r + 1 && abs(shown.y[i] - v) < r + 6));
        const free = spots.find(clear);
        if (!free) return;
        draw.text(text, free[0], free[1] + 4.5, { color: "#272c2f", size: 12, bold: true, align: "middle" });
        written.push([...free, wide]);
      };
      if (count) label(0);
      if (count > 1) label(count - 1);
    } }, p => {
      if (!made || note) {
        const w = note ? note.length * 8 + 20 : 28;
        p.rect((width - w) / 2, paper.height / 2 - 11, w, 22, "#f0ecd9");
        return void p.show(note || null, 10, 0, width - 20, paper.height);
      }
      const [across, down] = axisLetters[plane], floor = plane === "Floor";
      p.show(across, width - 11, paper.height / 2 - 9, undefined, undefined, { color: "x", size: 12 });
      p.show(down, width / 2 + 10, floor ? paper.height - 11 : 11, undefined, undefined, { color: floor ? "z" : "y", size: 12 });
      for (const { at, from } of pins) if (from) p.path([from, at], { stroke: "steel", width: 2 });
      for (const { at, cross, onDrag } of pins) {
        if (!inside(...at)) continue;
        const locked = Object.keys(onDrag).every(key => typeOf(key));
        handle(p, at, { cross, onDrag, dot: locked ? "cable" : "bright" });
      }
    });
    const stepped = { step: 1 };
    return plate(row(
      column(
        (wired ? canvas(264, 34, p => p.show(layout, 0, 0, 264, 34, { type: guidedBy, id: "layout", onPress: { layout: ({ value }) => value } })) : field("layout", { label: "" }).width(264)).ports({ input: "guide" }),
        readout(items && plural(items.length, "item") + (made ? " → " + plural(made.length, "place") : ""), { color: "cable" }).ports({ input: "items" }),
        (grid || !listed) && field("count", { max: limit }),
        grid && !listed && field("rows", { max: limit }),
        layout === "Ring" && field("radius", stepped),
        !guided && field("rotation", stepped),
        layout === "Line" && (Array.isArray(spacing) ? field("spacing.0", stepped).ports({ input: "spacing" }) : field("spacing", stepped)),
        grid && field("spacing", { ...stepped, names: axisLetters[plane] }),
        !guided && field("position", stepped),
        scattered && field("seed"),
      ),
      column(
        face.ports({ output: "places" }),
        !(solid && turn === "Upright") && field("plane"),
        !(scattered && guide && !solid) && field("turn"),
      ),
    ).style({ align_items: "FlexStart" }));
  },
});
