function dial(value, binding, driven = !binding) {
  const { face, ink } = instruments;
  const valid = Array.isArray(value) && value.length === 2 &&
    value.every(Number.isFinite) && value.some(n => n !== 0);
  const angle = valid ? Math.atan2(value[1], value[0]) : 0;
  const size = 116, c = size / 2;
  const at = (a, r, drop = 0) => [c + r * Math.cos(a), c - r * Math.sin(a) + drop].map(n => Math.round(n * 100) / 100);
  const surface = face(size, size, p => {
    const { draw, path, line, text } = p, { linear } = gp;
    draw.circle(c, c, 57, { fill: linear("#ffffff", "#7d888c") });
    draw.circle(c, c, 56, { fill: linear("#f4f6f4", "#dfe3e2") });
    let marks = "";
    for (let i = 0; i < 24; i++) if (i % 6 > 1 && i % 6 < 5) {
      const a = i * Math.PI / 12;
      marks += "M" + at(a, i % 3 ? 43 : 41) + "L" + at(a, 47);
    }
    path(marks, "#5d686b", 1.2);
    text(c + 45.5, c + 4, "0", ink, 10.8);
    text(c, c - 42, "90", ink, 10.8);
    text(c - 43.6, c + 4, "180", ink, 10.8);
    text(c, c + 50, "270", ink, 10.8);
    const body = 18, nose = 31.6, spread = Math.acos(body / nose), turn = Math.cos(angle) < 0 ? -1 : 1;
    const outline = drop => `M${at(angle, nose, drop)}L${at(angle + spread, body, drop)}` +
      `A${body} ${body} 0 1 0 ${at(angle - spread, body, drop)}Z`;
    draw.path(outline(5), { fill: "#0b101338" });
    draw.path(outline(3), { fill: "#0b101350" });
    const [side, light, top, cap] = driven ? ["#99a5a9", "#ffffff40", ["#eef2f1", "#7d898d"], ["#c3cccd", "#a3afb3"]]
      : ["#2b3539", "#ffffff26", ["#66747a", "#1a2225"], ["#39464b", "#2b3539"]];
    path(outline(0), "#0b0f11", 1.6, side);
    draw.path(`M${at(angle, nose - 1)}L${at(angle + turn * spread, body - 0.6)}L${at(angle, 0)}Z`, { fill: light });
    draw.circle(c, c, body - 3, { fill: linear(...top) });
    draw.circle(c, c, body - 4.2, { fill: linear(...cap) });
    const index = (drop, color, width) => line(...at(angle, 5, drop), ...at(angle, nose - 3.5, drop), color, width);
    if (valid) index(0, driven ? ink : "#f5f4ec", 3);
    else {
      index(0.7, "#ffffff48", 3);
      index(-0.2, driven ? "#7d898d" : "#0b0f11", 2.6);
    }
  });
  if (binding) surface.cursor("crosshair").onDrag({ type: "direction", binding });
  return ui.fixed(size, size, surface);
}

function plot(value) {
  const samples = (Array.isArray(value) ? value.slice(0, 128) : [value]).filter(Number.isFinite);
  const peak = Math.max(1, ...samples.map(Math.abs));
  const { face, mint } = instruments;
  return ui.fill({ width: 180, height: 82 }, face(180, 82, p => {
    p.well(0, 0, 180, 82);
    p.graticule(10, 9, 170, 73, 8, 4);
    const points = samples.map((v, i) => [10 + i * 160 / Math.max(samples.length - 1, 1), 41 - v / peak * 32]);
    if (points.length > 1) p.trace("M" + points.join("L"), mint);
    if (points.length) p.draw.circle(...points.at(-1), 2.7, { fill: mint });
  }));
}
