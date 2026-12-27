import { gp, input, instruments, node, texture, ui, type Monitor, type Picture, type Tools, setting, string, write } from "@gemma/core";
import { monitor } from "@gemma/core/internal.ts";

const width = 252, height = 124, { min, max } = Math;

function places(monitors: readonly Monitor[]) {
  const left = min(...monitors.map(m => m.place[0])), top = min(...monitors.map(m => m.place[1]));
  const wide = max(...monitors.map(m => m.place[0] + m.place[2])) - left, high = max(...monitors.map(m => m.place[1] + m.place[3])) - top;
  const { scale, box: [x, y] } = gp.fit([wide, high], { width, height }, 10);
  return monitors.map(({ place: [at, up, w, h], ...m }) => ({
    ...m, x: x + (at - left) * scale + 2, y: y + (up - top) * scale + 2, w: w * scale - 4, h: h * scale - 1,
  }));
}

type Laid = ReturnType<typeof places>[number];

function dashes(x: number, y: number, w: number, h: number) {
  const side = (long: number, at: (n: number) => string) => {
    const count = Math.round(long / 9), step = long / (count - 0.4);
    return Array.from({ length: count }, (_, i) => `M${at(i * step)}L${at(i * step + 0.6 * step)}`).join("");
  };
  return [y, y + h].map(up => side(w, n => `${x + n} ${up}`)).join("") + [x, x + w].map(along => side(h, n => `${along} ${y + n}`)).join("");
}

function lost(p: Tools, { name, x, y, w, h }: Laid) {
  const { amber } = instruments, middle = x + w / 2, center = y + h / 2;
  p.path(dashes(x, y, w, h), amber, 1.4);
  p.text(name, middle, center - 2, amber, 12, "middle", w - 8);
  p.text("Not connected", middle, center + 13, amber, 11, "middle", w - 6);
}
const ring = ({ draw, width, height }: Tools) => draw.rect(1, 1, width - 2, height - 2, { radius: 5, stroke: instruments.amber, strokeWidth: 2 });
const shows = (image: Picture | null) => (p: Tools) => {
  p.draw.rect(0, 0, p.width, p.height, { radius: 6, fill: "#000000" });
  if (image) p.picture(image, 2, 2, p.width - 4, p.height - 4);
  ring(p);
};
const tells = ({ name, width, height }: Laid, chosen: boolean) => (p: Tools, x: number, y: number, color: string) => {
  p.text(name, x, y - 1, color, 12, "middle", p.width - 10);
  p.text(`${width} × ${height}`, x, y + 13, color, 11, "middle", p.width - 8);
  if (chosen) ring(p);
};

export default node({
  name: "Screen",
  description: "Show a picture on a whole monitor or projector",
  tags: ["output", "projector", "fullscreen", "full screen", "monitor", "display", "window", "beamer", "show", "stage", "present", "projection"],
  accent: "#b7c4ff",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M1.8 3H16.2V12.4H1.8Z" fill="currentColor" fill-opacity=".35"/><path d="M9 12.4V15.4M5.6 15.4H12.4"/>
  </svg>`,
  settings: { monitor: setting(string(), "") },
  inputs: { image: input(texture(), null, "The picture to show.") },
  outputs: {},
  execute({ image }) {
    const name = monitor();
    if (name) write(`screen:${name.replaceAll("?", "%3F")}`, image);
    return {};
  },
  display({ config, error, ports, windows: { monitors, open } }) {
    const image = ports.image.value, fault = error ?? (open && image && instruments.faultOf(image)), near = monitors.filter(m => !m.gone || m.id === open), shown = near.length ? places(near) : [];
    const desk = instruments.face(width, height, p => {
      p.well(0, 0, width, height);
      if (!shown.length) p.note("—");
      for (const m of shown) if (m.gone) lost(p, m);
    });
    const keys = shown.map(m => {
      const press = ui.window("monitor", m.id), down = m.id === open;
      const key = m.gone ? gp.div().onPress(press)
        : instruments.key([press, down ? shows(fault ? null : image) : tells(m, m.id === config.monitor), false, { down }], m.w, m.h);
      return key.absolute().left(m.x).top(m.y).size(m.w, m.h);
    });
    const complaint = fault ? [instruments.face(width, height, p => instruments.complain(p, fault)).absolute().inset(0)] : [];
    return [ui.ports(ui.fixed(width, height, gp.div().relative().size(width, height).children([desk, ...keys, ...complaint])), { input: "image" })];
  },
});
