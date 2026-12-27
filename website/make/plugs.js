import { el, fine, html } from "../site/docs/card.js";
import { face } from "./faces.js";

const FADE = [[-2, 1], [-1, 0.84], [0, 0.5], [1, 0.16], [2, 0]];
const spots = spots => spots.map(spot => spot.map(fine).join(" ")).join("L");

function shapes(defs) {
  const filled = ([from, to]) => {
    if (from === to) return from;
    const id = `ramp-${from.slice(1)}-${to.slice(1)}`;
    defs.set(id, el("linearGradient", { id, x2: 0, y2: 1 }, el("stop", { "stop-color": from }), el("stop", { offset: 1, "stop-color": to })));
    return `url(#${id})`;
  };
  const shaded = ([radius, depth, blur], color) => {
    const id = `shade-${fine(radius)}-${fine(blur)}`.replaceAll(".", "_"), reach = radius + 2 * blur;
    defs.set(id, el("radialGradient", { id }, FADE.map(([way, share]) => el("stop", { offset: fine((radius + way * blur) / reach), "stop-color": color, "stop-opacity": share }))));
    return { cy: fine(depth), r: fine(reach), fill: `url(#${id})` };
  };
  return ({ disk, ramp, sleeve, lines, width, shadow, color }) => {
    if (disk) return el("circle", { r: fine(disk), fill: filled(ramp) });
    if (sleeve) return el("path", { d: `M${spots(sleeve)}Z`, fill: filled(ramp) });
    if (lines) return el("path", { d: lines.map(ends => `M${spots(ends)}`).join(""), stroke: color, "stroke-width": fine(width) });
    return el("circle", shaded(shadow, color));
  };
}

const rim = ([{ disk, ramp, shadow, color }], lip) => shadow ? `0 ${fine(shadow[1])}px ${fine(2 * shadow[2])}px ${color}` : `0 0 0 ${fine(disk - lip)}px ${ramp[0]}`;

export async function plugs() {
  const { problem, socket, cap, boots, rings } = await face("fittings");
  if (problem) return { rings: "", defs: "", jack: "" };
  const lip = Math.max(...socket.map(({ disk }) => disk)), own = new Map(), all = new Map(), shape = shapes(all);
  const group = (id, parts) => el("g", { id }, parts.map(shape));
  const groups = [group("cap", cap.filter(({ lines }) => !lines)), group("mark", cap.filter(({ lines }) => lines)), ...Object.entries(boots).map(([side, parts]) => group("boot-" + side, parts))];
  const styles = Object.entries(rings).map(([role, parts]) => `--${role}:${rim(parts, lip)}`).join(";");
  const eye = socket.map(shapes(own));
  return {
    rings: `<style>:root{${styles}}</style>`,
    defs: html(el("svg", { class: "hidden", "aria-hidden": "true" }, el("defs", null, [...all.values()], groups))),
    jack: html(el("svg", { xmlns: "http://www.w3.org/2000/svg", viewBox: [-lip, -lip, 2 * lip, 2 * lip].map(fine).join(" "), width: fine(2 * lip), height: fine(2 * lip) }, [...own.values()], eye)),
  };
}
