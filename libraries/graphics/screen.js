import { gp, instruments, mediaError, texture, ui } from "@gemma/core";
import { remoteOf } from "./pass.js";
import { resized } from "./resize.js";

const width = 252, height = 124, rim = 10, { min, max } = Math;

function places(monitors) {
  const left = min(...monitors.map(m => m.place[0])), top = min(...monitors.map(m => m.place[1]));
  const wide = max(...monitors.map(m => m.place[0] + m.place[2])) - left, high = max(...monitors.map(m => m.place[1] + m.place[3])) - top;
  const scale = min((width - 2 * rim) / wide, (height - 2 * rim) / high);
  const x = (width - wide * scale) / 2, y = (height - high * scale) / 2;
  return monitors.map(({ place: [at, up, w, h], ...m }) => ({
    ...m, x: x + (at - left) * scale + 2, y: y + (up - top) * scale + 2, w: w * scale - 4, h: h * scale - 4,
  }));
}

function dashes(x, y, w, h) {
  const side = (long, at) => {
    const count = Math.round(long / 9), step = long / (count - 0.4);
    return Array.from({ length: count }, (_, i) => `M${at(i * step)}L${at(i * step + 0.6 * step)}`).join("");
  };
  return [y, y + h].map(up => side(w, n => `${x + n} ${up}`)).join("") + [x, x + w].map(along => side(h, n => `${along} ${y + n}`)).join("");
}

function monitor(p, { name, x, y, w, h, width, height, gone }, { open, chosen, image }) {
  const { draw, text, path } = p, { ivory, low, amber } = instruments, middle = x + w / 2, center = y + h / 2;
  if (open && !gone) {
    draw.rect(x, y, w, h, { radius: 3, fill: "#000000" });
    if (image) p.picture(image, x, y, w, h);
    draw.rect(x - 1, y - 1, w + 2, h + 2, { radius: 3, stroke: amber, strokeWidth: 2 });
    return;
  }
  if (gone) path(dashes(x, y, w, h), amber, 1.4);
  else draw.rect(x, y, w, h, { radius: 3, fill: "#ffffff0c", stroke: chosen ? ivory : low, strokeWidth: 1.4 });
  text(middle, center - 2, name, gone ? amber : chosen ? ivory : low, 12, "middle", w - 8);
  text(middle, center + 13, gone ? "Not connected" : `${width} × ${height}`, gone ? amber : low, 11, "middle", w - 6);
}

export default {
  name: "Screen",
  description: "Show a picture on a whole monitor or projector",
  tags: ["output", "projector", "fullscreen", "full screen", "monitor", "display", "window", "beamer", "show", "stage", "present"],
  accent: "#b7c4ff",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M1.8 3H16.2V12.4H1.8Z" fill="currentColor" fill-opacity=".35"/><path d="M9 12.4V15.4M5.6 15.4H12.4"/>
  </svg>`,
  config: { monitor: "" },
  view: ["monitor"],
  window: { monitor: "monitor", fit: (image, size) => remoteOf(resized(image, size, "whole", [0, 0])) },
  inputs: { image: texture() },
  outputs: {},
  display({ config, error, ports, windows: { monitors, open } }) {
    const image = ports.image.value, fault = error ?? (open && image && mediaError(image)), near = monitors.filter(m => !m.gone || m.id === open), shown = near.length ? places(near) : [];
    const face = instruments.face(width, height, p => {
      p.well(0, 0, width, height);
      if (!shown.length) p.note("—");
      for (const m of shown) monitor(p, m, { open: m.id === open, chosen: m.id === config.monitor, image: fault ? null : image });
      if (fault) instruments.complain(p, fault, width, height);
    });
    const presses = shown.map(m => gp.div().absolute().left(m.x).top(m.y).size(m.w, m.h)
      .cursor("pointer").onPress(ui.window("monitor", m.id)));
    return [ui.ports(ui.fixed(width, height, gp.div().relative().size(width, height).children([face, ...presses])), { input: "image" })];
  },
};
