import { gp, type Mesh, type Vector2, type Vector4 } from "@gemma/core";
import { vectors } from "@gemma/core/internal.ts";
import { about } from "@gemma/graphics/pass.ts";
import { dash, markup, polyline } from "@gemma/graphics";
import { canvas } from "@gemma/ui";
import { chain, type Drawing } from "@gemma/graphics/drawing.ts";
import { along, at, axes, inverse, level, nearest, plan, type Faces, type Seat } from "./attachment.ts";
import { fraction, grip, mark, pin, tag, turn } from "./surface-view.ts";
import { rhythm, unfold } from "./unfolding.ts";

type Sheet = ReturnType<typeof arrange>;
interface Mat {
  readonly preview: boolean; readonly mesh?: Mesh; readonly spot?: Seat | null; readonly rotation: number | undefined; readonly net: Drawing | null | undefined;
  readonly unit: number; readonly bare: boolean; readonly face: number | undefined; readonly u: number | undefined; readonly v: number | undefined;
}
const { hypot, max, min } = Math, { plus, times } = vectors;
const table = { width: 300, height: 230, margin: 27 }, arm = 24;

function arrange(faces: Faces) {
  const sheet = unfold(faces), [w, h] = sheet.size;
  const scale = min((table.width - 2 * table.margin) / (w || 1), (table.height - 2 * table.margin) / (h || 1));
  return { ...sheet, scale, px: ([x, y]: Vector2): Vector2 => [table.width / 2 + x * scale, table.height / 2 - y * scale] };
}
function planted(faces: Faces, spot: Seat, { places, scale }: Sheet): { readonly foot: Vector2; readonly ways: Vector4 } {
  const place = places[plan(faces).index.get(spot.face) ?? 0], held = (n: number, size: number) => max((10 - size / 2) / scale, min((size / 2 - 10) / scale, n));
  const [x, y] = at(place, spot.point), [a, b, c, d] = chain([place[0], place[1], place[2], place[3], 0, 0], [...spot.turn, 0, 0]);
  return { foot: [held(x, table.width), held(y, table.height)], ways: [a, b, c, d] };
}

function slide(faces: Faces, spot: Seat, sheet: Sheet, { foot, ways }: ReturnType<typeof planted>, face: number | undefined, u: number, v: number) {
  return pin({ face, across: u, up: v }, ({ dx, dy }, anywhere) => {
    const { cells, sheets, index } = plan(faces), by: Vector2 = [dx / sheet.scale, -dy / sheet.scale];
    const place = (point: Vector2, { size }: { readonly size: Vector2 }) => point.map((n, i) => fraction(n / size[i], size[i] * sheet.scale));
    if (anywhere) {
      const hand = plus(foot, by);
      let best = { away: Infinity, point: hand, face: 0 };
      for (const cell of cells) {
        const near = nearest(cell, at(inverse(sheet.places[cell.face]), hand));
        if (near.away < best.away) best = { ...near, face: cell.face };
      }
      const [u, v] = place(best.point, sheets[best.face]);
      return { face: sheets[best.face].id, across: u, up: v };
    }
    const home = sheets[index.get(spot.face) ?? 0], [w, h] = home.size, way = along(inverse([...ways, 0, 0]), by);
    const [across, up] = place([max(0, min(w, u * w + way[0])), max(0, min(h, v * h + way[1]))], home);
    return { across, up };
  });
}

function pointer(ways: Vector4, angle: number) {
  const tip = along(ways, axes({ turn: level }, angle)), length = hypot(...tip) || 1;
  return times(tip, arm / length);
}

export function mat({ preview, mesh, spot, rotation, net, unit, bare, face, u, v }: Mat) {
  const { width, height } = table, faces = mesh && about(mesh).faces, sheet = faces?.length ? arrange(faces) : null, opacity = preview ? 0.48 : 1;
  const board = gp.div().size(width, height).relative().overflowHidden().child(canvas(width, height, p => {
    p.rect(0, 0, width, height, "glass");
    if (!sheet) return void p.show(null, 0, 0, width, height);
    const pitch = 22;
    let grid = "";
    for (let x = width / 2 % pitch; x < width; x += pitch) grid += `M${x} 4V${height - 4}`;
    for (let y = height / 2 % pitch; y < height; y += pitch) grid += `M4 ${y}H${width - 4}`;
    p.path(grid, { stroke: "#d8f0e01e", width: 0.8 });
  }));
  if (!sheet || !faces) return board;
  const print = gp.div().absolute().inset(0).opacity(opacity);
  if (!bare) print.child(gp.canvas(({ draw }) => {
    const outline = (by: Vector2) => sheet.outlines.map(points => gp.trail(points.map(q => plus(sheet.px(q), by)), true)).join("");
    draw.path(outline([0.8, 2]), { fill: "#0b101340", nonzero: true });
    draw.path(outline([0, 0]), { fill: "#f7f3e6", nonzero: true });
  }, { width, height }).absolute().inset(0));
  const art = { layers: net?.layers.filter(({ stroke }) => !stroke) ?? [] };
  if (art.layers.length) print.child(gp.svg(`<svg viewBox="0 0 ${width} ${height}">${markup(art, { width, height, scale: sheet.scale / unit })}</svg>`, { width, height }).absolute().inset(0));
  const place = spot && planted(faces, spot, sheet), [x, y] = sheet.px(place?.foot ?? [0, 0]);
  print.child(canvas(width, height, p => {
    const ink = bare ? "#eaf5ee" : "#263034";
    const dashes = sheet.folds.map(edge => edge.map(sheet.px)).flatMap(edge => dash(polyline(edge), rhythm(edge, 1)).contours);
    if (dashes.length) p.path(dashes.map(({ knots }) => gp.trail(knots.map(([x, y]): Vector2 => [x, y]))).join(""), { stroke: ink + "b0", width: 1.1 });
    if (sheet.outlines.length) p.path(sheet.outlines.map(points => gp.trail(points.map(sheet.px), true)).join(""), { stroke: ink, width: 1.4 });
    faces.forEach(({ id }, i) => {
      const at = mark(sheet.corners[i].map(sheet.px));
      if (at && (!place || hypot(at[0] - x, at[1] - y) > 16)) tag(p, at, id, id === spot?.face, ink + "c0", 11);
    });
  }).absolute().inset(0));
  board.child(print);
  return board.child(canvas(width, height, p => {
    const long = 10 ** Math.ceil(Math.log10(16 / sheet.scale)), end = 10 + long * sheet.scale, low = height - 12;
    p.path(`M10 ${low - 4}V${low + 4}M10 ${low}H${end}M${end} ${low - 4}V${low + 4}`, { stroke: "#b1c4c4", width: 1.4 });
    p.show(long, end + 7, low - 9, 94, 18, { color: "#b1c4c4", size: 11, align: "start" });
    if (!place || u === undefined || v === undefined) return;
    if (!spot.lost && rotation !== undefined) {
      const tip = pointer(place.ways, rotation), end: Vector2 = [x + tip[0], y - tip[1]];
      p.path([[x, y], end], { stroke: "steel", width: 3.4 });
      grip(p, end, turn(rotation, place.ways, tip));
    }
    grip(p, [x, y], slide(faces, spot, sheet, place, face, u, v), true);
  }).absolute().inset(0));
}
