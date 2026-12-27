import { gp, instruments, ui, type Mesh, type Tools, type Vector2, type Vector4 } from "@gemma/core";
import { vectors } from "@gemma/core/internal.ts";
import { about } from "@gemma/graphics/pass.ts";
import { dash, markup, polyline } from "@gemma/graphics";
import { pin as peg } from "@gemma/graphics/board.ts";
import { chain, type Drawing } from "@gemma/graphics/drawing.ts";
import { along, at, axes, inverse, level, nearest, plan, type Faces, type Seat } from "./attachment.ts";
import { begun, mark, tag, turn, type Drag } from "./surface-view.ts";
import { rhythm, unfold } from "./unfolding.ts";

type Sheet = ReturnType<typeof arrange>;
interface Mat {
  readonly preview: boolean; readonly mesh: Mesh | null; readonly spot: Seat | null; readonly rotation: number | null; readonly net: Drawing | null | undefined;
  readonly unit: number; readonly bare: boolean; readonly held: boolean; readonly fixed: boolean;
}
const { ceil, hypot, log10, max, min } = Math, { plus, times } = vectors;
const table = { width: 300, height: 230, margin: 27 }, arm = 22;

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

export const actions = {
  pin(drag: Drag) {
    const { dx, dy, settled } = drag, { found, u, v, free } = begun(drag);
    if (!found || u === null || v === null || !dx && !dy) return {};
    const { spot, mesh } = found, { faces } = about(mesh), sheet = arrange(faces), { cells, sheets, index } = plan(faces), { foot, ways } = planted(faces, spot, sheet);
    const by: Vector2 = [dx / sheet.scale, -dy / sheet.scale];
    const place = (point: Vector2, { size }: { readonly size: Vector2 }) => point.map((n, i) => settled(n / size[i], 1 / (size[i] * sheet.scale), 0.5));
    if (free.length === 3) {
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
    return { ...free.includes("across") && { across }, ...free.includes("up") && { up } };
  },
  turn(drag: Drag) {
    const { found, rotation } = begun(drag);
    if (!found || rotation === null || !drag.dx && !drag.dy) return {};
    const { faces } = about(found.mesh), { ways } = planted(faces, found.spot, arrange(faces));
    return turn(drag, ways, pointer(ways, rotation));
  },
};
function pointer(ways: Vector4, angle: number) {
  const tip = along(ways, axes({ turn: level }, angle)), length = hypot(...tip) || 1;
  return times(tip, arm / length);
}

function ruler({ path, text }: Pick<Tools, "path" | "text">, scale: number) {
  const long = 10 ** ceil(log10(16 / scale)), end = 10 + long * scale, y = table.height - 11, ink = "#d8f0e0";
  path(`M10 ${y - 4}V${y + 4}M10 ${y}H${end}M${end} ${y - 4}V${y + 4}`, ink, 1.4);
  text(instruments.numberText(long, { digits: 6 }), end + 7, y + 4, ink, 12, "start");
}

export function mat({ preview, mesh, spot, rotation, net, unit, bare, held, fixed }: Mat) {
  const { width, height } = table, faces = mesh && about(mesh).faces, sheet = faces?.length ? arrange(faces) : null, { linear } = gp;
  const layer = (paint: (p: Tools) => void) => instruments.face(width, height, paint).absolute().left(0).top(0).size(width, height);
  const board = gp.div().sizeFull().relative().child(layer(p => {
    const { draw, path } = p, pitch = 22;
    p.opening(0, 0, width, height);
    draw.rect(1, 1, width - 2, height - 2, { radius: 3, fill: linear("#2c6354", "#245246") });
    let grid = "";
    for (let x = width / 2 % pitch; x < width; x += pitch) grid += `M${x} 1V${height - 1}`;
    for (let y = height / 2 % pitch; y < height; y += pitch) grid += `M1 ${y}H${width - 1}`;
    path(grid, "#d8f0e01e", 0.8);
    if (!sheet) return p.note("—", { color: "#d8f0e0" });
    if (bare) return;
    const outline = (by: Vector2) => sheet.outlines.map(points => gp.trail(points.map(q => plus(sheet.px(q), by)), true)).join("");
    draw.path(outline([0.8, 2]), { fill: "#0b101340", nonzero: true });
    draw.path(outline([0, 0]), { fill: "#f7f3e6", nonzero: true });
  }));
  if (faces && sheet) {
    const art = { layers: net?.layers.filter(({ stroke }) => !stroke) ?? [] };
    if (art.layers.length) board.child(gp.div().absolute().left(1).top(1).size(width - 2, height - 2).overflowHidden()
      .child(gp.svg(`<svg viewBox="0 0 ${width} ${height}">${markup(art, { width, height, scale: sheet.scale / unit })}</svg>`, { width, height })
        .absolute().left(-1).top(-1)));
    const place = spot && planted(faces, spot, sheet), [x, y] = sheet.px(place?.foot ?? [0, 0]);
    const tip = place && !spot.lost && rotation !== null ? pointer(place.ways, rotation) : null, end: Vector2 | null = tip && [x + tip[0], y - tip[1]];
    board.child(layer(p => {
      const { draw, path } = p, ink = bare ? "#eaf5ee" : "#263034";
      const dashes = sheet.folds.map(edge => edge.map(sheet.px)).flatMap(edge => dash(polyline(edge), rhythm(edge, 1)).contours);
      if (dashes.length) path(dashes.map(({ knots }) => gp.trail(knots.map(([x, y]): Vector2 => [x, y]))).join(""), ink + "b0", 1.1);
      if (sheet.outlines.length) path(sheet.outlines.map(points => gp.trail(points.map(sheet.px), true)).join(""), ink, 1.4);
      faces.forEach(({ id }, i) => {
        const at = mark(sheet.corners[i].map(sheet.px));
        if (at) tag(p, at, id, id === spot?.face, ink + "c0", 11);
      });
      if (preview) p.veil({ ground: "#28594c" });
      ruler(p, sheet.scale);
      if (end) {
        p.rod(x, y, ...end, 3.4);
        p.bead(...end, 5.4, fixed, instruments.axisGlow[0]);
      }
      if (place) peg(p, [x, y], { cross: true, locked: held });
      draw.rect(0.5, 0.5, width - 1, height - 1, { radius: 4, stroke: "#5e686b", strokeWidth: 1 });
      p.lip(0, 0, width, height, { ends: 5 });
    }));
    if (end) board.child(instruments.grip(end, !fixed && "turn"));
    if (place) board.child(instruments.grip([x, y], !held && "pin"));
  } else board.child(layer(p => p.lip(0, 0, width, height, { ends: 5 })));
  return ui.fixed(width, height, board);
}
