function materials({ draw, path, line }) {
  const { linear } = gp;
  const metals = {
    steel: { edge: "#39454a", dark: "#7d8a8e", mid: "#b7c1c3", light: "#f9fcfb" },
    brass: { edge: "#5c3b14", dark: "#a4702f", mid: "#d9a656", light: "#ffedbf" },
  };
  const cast = lift => ({ y: lift, blur: 0.7 * lift, color: "#0b10137c" });
  const lit = (x1, y1, x2, y2) => {
    const length = Math.hypot(x2 - x1, y2 - y1) || 1;
    const nx = (y2 - y1) / length, ny = (x1 - x2) / length;
    return ny < -1e-6 || (Math.abs(ny) <= 1e-6 && nx < 0) ? [nx, ny] : [-nx, -ny];
  };

  function rod(x1, y1, x2, y2, width, metal = "steel", { shadow = true } = {}) {
    const m = metals[metal], [nx, ny] = lit(x1, y1, x2, y2);
    const lay = (offset, color, w) =>
      line(x1 + nx * offset, y1 + ny * offset, x2 + nx * offset, y2 + ny * offset, color, w);
    if (shadow) line(x1 + 0.6, y1 + width * 0.3 + 1.4, x2 + 0.6, y2 + width * 0.3 + 1.4, "#0b101338", width);
    lay(0, m.edge, width);
    if (width > 4.5) lay(width * 0.06, m.dark, width * 0.8);
    lay(width * 0.13, m.mid, width * 0.56);
    lay(width * 0.21, m.light, width * 0.2);
  }
  function wire(d, width, metal = "steel") {
    const m = metals[metal];
    path(d, m.edge, width);
    path(d, m.dark, width * 0.78);
    path(d, m.mid, width * 0.5);
    path(d, m.light, width * 0.2);
  }
  function disc(x, y, r, metal = "steel", { shadow = true } = {}) {
    const m = metals[metal];
    draw.circle(x, y, r, { fill: m.edge, ...(shadow ? { shadow: cast(Math.min(r * 0.12, 1) + 0.6) } : {}) });
    draw.circle(x, y, r - 0.7, { fill: linear(m.light, m.dark) });
    if (r > 4.5) draw.circle(x, y, r - Math.max(1.4, r * 0.16), { fill: linear(m.dark, m.mid) });
  }
  function screw(x, y, r = 3.6) {
    disc(x, y, r, "steel", { shadow: false });
    line(x - r * 0.6, y + r * 0.4, x + r * 0.6, y - r * 0.4, "#3c484c", r * 0.36);
  }
  function opening(x, y, width, height, { radius = corners.control, fill = "#0e1416" } = {}) {
    draw.rect(x, y, width, height, { radius, fill: linear("#5e686b", "#ffffff") });
    draw.rect(x + 1, y + 1, width - 2, height - 2, { radius: radius - 1, fill });
  }
  function lip(x, y, width, height, { ends = 0 } = {}) {
    draw.rect(x + 1, y + 1, width - 2, 9, { radius: corners.detail, fill: linear("#060b0db0", "#060b0d00") });
    if (!ends) return;
    draw.rect(x + 1, y + 1, ends, height - 2, { fill: linear("#060b0dc0", "#060b0d00", 90) });
    draw.rect(x + width - 1 - ends, y + 1, ends, height - 2, { fill: linear("#060b0d00", "#060b0dc0", 90) });
  }
  function tape(x, y, width, height, { pitch = 12, origin = x + 9, locked } = {}) {
    draw.rect(x, y, width, height, { fill: locked ? linear("#101a1e", "#243537") : linear("#f7f3e4", "#ebe6d2") });
    let holes = "";
    for (let at = origin + pitch * Math.ceil((x - 2 - origin) / pitch); at < x + width + 2; at += pitch)
      for (const edge of [y + 5, y + height - 5])
        holes += `M${Math.round(100 * (at - 2)) / 100} ${edge}a2 2 0 0 1 4 0a2 2 0 0 1-4 0Z`;
    draw.path(holes, { fill: locked ? "#070c0e" : "#1a2123" });
  }
  function shutter(x, y, width, height, { slat = 8, shade = 6 } = {}) {
    draw.rect(x, y, width, height, { fill: "#39454a", shadow: cast(1.4) });
    for (let at = y; at < y + height - 0.8; at += slat)
      draw.rect(x, at, width, Math.min(slat, y + height - at) - 0.8, { fill: linear("#f2f5f3", "#97a3a7") });
    draw.rect(x, y, shade, height, { fill: linear("#060b0dc0", "#060b0d00", 90) });
    draw.rect(x + width - shade, y, shade, height, { fill: linear("#060b0d00", "#060b0dc0", 90) });
  }
  const still = { edge: "#0c1517", fill: "#17302f" };
  function driven(d) {
    draw.path(d, { stroke: still.edge, strokeWidth: 3.6, round: true });
    draw.path(d, { fill: still.fill, stroke: host.mint, strokeWidth: 1.2, round: true });
  }
  function handle(x, y, width, height, radius, locked, color) {
    const { ivory, mint } = host, lay = (by, look) => draw.rect(x + by, y + by, width - 2 * by, height - 2 * by, { radius: Math.max(0, radius - by), ...look });
    if (locked) {
      lay(0, { fill: still.edge });
      lay(0.9, { fill: still.fill, stroke: mint, strokeWidth: 1.2 });
    } else {
      lay(0, { fill: "#0f1416", ...(!color && { shadow: cast(1.3) }) });
      lay(color ? 1.4 : 0.9, { fill: color ? linear(gp.blend(color, "#ffffff", 0.4), color) : linear("#626d72", "#1a2023") });
    }
    return locked ? mint : ivory;
  }
  function bead([x, y], r, locked, color) {
    const ink = handle(x - r, y - r, 2 * r, 2 * r, r, locked, color);
    if (locked && color) draw.circle(x, y, 0.32 * r, { fill: ink });
    return ink;
  }
  return { cast, rod, wire, disc, screw, opening, lip, tape, shutter, driven, handle, bead };
}
