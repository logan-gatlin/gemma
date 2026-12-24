import { gp, instruments, ui, vectors } from "@gemma/core";
import { dash, markup, polyline } from "@gemma/graphics";
import { grip, pin as peg } from "@gemma/graphics/board.js";
import { chain } from "@gemma/graphics/drawing.js";
import { along, at, axes, inverse, nearest, plan } from "./attachment.js";
import { mark, reach, settle, start, tag, turn } from "./surface-view.js";
import { rhythm, unfold } from "./unfolding.js";

const { ceil, hypot, log10, max, min } = Math, { plus, times } = vectors;
const table = { width: 300, height: 230, margin: 27 }, arm = 22;

function arrange(faces) {
  const sheet = unfold(faces), [w, h] = sheet.size;
  const scale = min((table.width - 2 * table.margin) / (w || 1), (table.height - 2 * table.margin) / (h || 1));
  return { ...sheet, scale, px: ([x, y]) => [table.width / 2 + x * scale, table.height / 2 - y * scale] };
}
function planted(faces, spot, { places, scale }) {
  const place = places[plan(faces).index.get(spot.face)], edge = [table.width, table.height].map(n => (n / 2 - 10) / scale);
  return {
    foot: at(place, spot.point).map((n, i) => max(-edge[i], min(edge[i], n))),
    ways: chain([...place.slice(0, 4), 0, 0], [...spot.turn, 0, 0]),
  };
}

export const actions = {
  pin(drag) {
    const { dx, dy, shift } = drag, { mesh, spot, face, u, v, free } = start(drag);
    if (!spot || !dx && !dy) return {};
    const { faces } = mesh, sheet = arrange(faces), { cells, sheets, index } = plan(faces), { foot, ways } = planted(faces, spot, sheet);
    const by = [dx, -dy].map(n => n * 2 * reach / sheet.scale * (shift ? 0.1 : 1));
    const place = (point, { size }) => point.map((n, i) => settle(n / size[i], size[i] * sheet.scale, shift));
    if (free.length === 3) {
      const hand = plus(foot, by);
      let best = { away: Infinity };
      cells.forEach(cell => {
        const found = nearest(cell, at(inverse(sheet.places[cell.face]), hand));
        if (found.away < best.away) best = { ...found, ...cell };
      });
      const [u, v] = place(best.point, sheets[best.face]);
      return { face: sheets[best.face].id, u, v };
    }
    const home = sheets[index.get(face)], way = along(inverse(ways), by);
    const moved = place([u, v].map((n, i) => max(0, min(home.size[i], n * home.size[i] + way[i]))), home);
    return Object.fromEntries(["u", "v"].flatMap((key, i) => free.includes(key) ? [[key, moved[i]]] : []));
  },
  turn(drag) {
    const { mesh, spot, angle } = start(drag);
    if (!spot || angle === null || !drag.dx && !drag.dy) return {};
    const { ways } = planted(mesh.faces, spot, arrange(mesh.faces));
    return turn(drag, ways, pointer(ways, angle));
  },
};
function pointer(ways, angle) {
  const tip = along(ways, axes({ turn: [1, 0, 0, 1] }, angle)), length = hypot(...tip) || 1;
  return times(tip, arm / length);
}

function ruler({ path, text }, scale, unit) {
  const units = 10 ** ceil(log10(16 / scale)), end = 10 + units * scale, y = table.height - 11, ink = "#d8f0e0";
  const [long, pixels] = [units, units * unit].map(n => instruments.formatNumber("default", n, { compact: true }).text);
  path(`M10 ${y - 4}V${y + 4}M10 ${y}H${end}M${end} ${y - 4}V${y + 4}`, ink, 1.4);
  text(end + 7, y + 4, `${long} ${units === 1 ? "unit" : "units"} = ${pixels} px`, ink, 12, "start");
}

export function mat({ preview, mesh, spot, angle, net, unit, sized, bare, held, fixed }) {
  const { width, height } = table, faces = mesh?.faces, sheet = faces?.length ? arrange(faces) : null, { linear } = gp;
  const layer = paint => instruments.face(width, height, paint).absolute().left(0).top(0).size(width, height);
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
    const outline = by => sheet.outlines.map(points => gp.trail(points.map(q => plus(sheet.px(q), by)), true)).join("");
    draw.path(outline([0.8, 2]), { fill: "#0b101340", nonzero: true });
    draw.path(outline([0, 0]), { fill: "#f7f3e6", nonzero: true });
  }));
  if (sheet) {
    const art = { layers: net?.layers.filter(({ stroke }) => !stroke) ?? [] };
    if (art.layers.length) board.child(gp.div().absolute().left(1).top(1).size(width - 2, height - 2).overflowHidden()
      .child(gp.svg(`<svg viewBox="0 0 ${width} ${height}">${markup(art, { width, height, scale: sheet.scale / unit })}</svg>`, { width, height })
        .absolute().left(-1).top(-1).size(width, height)));
    const place = spot && planted(faces, spot, sheet), [x, y] = place ? sheet.px(place.foot) : [];
    const tip = place && !spot.lost && angle !== null ? pointer(place.ways, angle) : null, end = tip && [x + tip[0], y - tip[1]];
    board.child(layer(p => {
      const { draw, path } = p, ink = bare ? "#eaf5ee" : "#263034";
      const dashes = sheet.folds.map(edge => edge.map(sheet.px)).flatMap(edge => dash({ contours: [polyline(edge)] }, rhythm(edge, 1)).contours);
      if (dashes.length) path(dashes.map(({ knots }) => gp.trail(knots)).join(""), ink + "b0", 1.1);
      if (sheet.outlines.length) path(sheet.outlines.map(points => gp.trail(points.map(sheet.px), true)).join(""), ink, 1.4);
      faces.forEach(({ id }, i) => {
        const at = mark(sheet.corners[i].map(sheet.px));
        if (at) tag(p, at, id, id === spot?.face, ink + "c0", 11);
      });
      if (preview) p.veil({ ground: "#28594c" });
      if (sized) ruler(p, sheet.scale, unit);
      if (tip) {
        p.rod(x, y, ...end, 3.4);
        draw.circle(...end, 5, { fill: fixed ? "#59666b" : "#6e1a12", shadow: p.cast(1.2) });
        draw.circle(...end, 4, { fill: fixed ? linear("#e4e9e9", "#98a4a8") : linear("#ff8a70", "#c8281a") });
      }
      if (place) peg(p, [x, y], { cross: true, locked: held });
      draw.rect(0.5, 0.5, width - 1, height - 1, { radius: 4, stroke: "#5e686b", strokeWidth: 1 });
      p.lip(0, 0, width, height, { ends: 5 });
    }));
    if (tip && !fixed) board.child(grip(end, "turn", reach));
    if (place && !held) board.child(grip([x, y], "pin", reach));
  } else board.child(layer(p => p.lip(0, 0, width, height, { ends: 5 })));
  return ui.fixed(width, height, board);
}
