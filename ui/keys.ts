const sink = 3, bed = "#24292c";
const keyTones: Table<Tone> = {
  white: ["#fffef8", "#deded7", "#ffffff", "#828481", host.ink],
  gray: ["#efeee7", "#cdcdc6", "#fbfbf8", "#7f827f", host.ink],
  red: ["#da4137", "#ae211e", "#ff9283", "#721714", "#ffffff"],
  amber: ["#ffdcae", "#f0a044", "#fff0da", "#8a5a20", host.ink],
  locked: ["#cfd7d9", "#a9b4b7", "#e3e9ea", "#7b868a", "#6c777b"],
};
function cap(draw: Paper, [x, y, width, height]: Vector4, radius: number, [from, to, edge, side]: Tone, down?: boolean) {
  const look = down ? { fill: gp.linear(gp.blend(side, to, 0.55), to), stroke: side } : { fill: gp.linear(from, to), stroke: edge };
  draw.rect(x, y, width, height, { radius, fill: side });
  draw.rect(x, y, width, height - sink, { radius, strokeWidth: 0.8, ...look });
}
function pushKeys() {
  const { linear } = gp;
  const wide = (radius: number, height: number, paint: (draw: Paper, width: number, radius: number) => void) =>
    gp.canvas(({ draw, width }) => paint(draw, width, radius), { width: 2 * radius, height }).absolute().inset(0);
  const capped = (tone: Tone, height: number, down?: boolean) => wide(corners.control, height, (draw, width, radius) => cap(draw, [0, 0, width, height], radius, tone, down));
  const needed = (label: string) => 13 * instruments.measure(label) + 20;
  function words(label: string, room: number, color: string) {
    const text = gp.text(label).color(color);
    if (needed(label) <= room) return text.truncate().fontSize(13);
    return text.overflowHidden().paddingX(8).fontSize(11).style({ text: { line_clamp: 2, text_align: "Center", line_height: length(13) } });
  }

  function key([press, label, locked, { tone = "white", down, joins } = {}]: Key, width: number, height: number): Element {
    const act = !!press && (typeof press === "string" ? ui.action(press) : press), look = locked ? keyTones.locked : typeof tone === "string" ? keyTones[tone] : tone, color = look[4], high = height - sink;
    const sunk = down === undefined ? 0 : instruments.travel("key:" + JSON.stringify(act), down ? sink : 0, down ? 85 : 215);
    const sign = typeof label === "string" ? words(label, width, color)
      : instruments.face(width, high, p => label(p, width / 2, high / 2, color)).size(width, high).shrink(0);
    return gp.div().relative().overflowHidden().rounded(corners.control).bg(bed)
      .child(gp.div().absolute().inset(0).top(sunk).bottom(-sunk).child(capped(look, height, down))
        .children(act && act.type === "learn" ? [capped(keyTones.amber, height).opacity(0).armed(look => look.opacity(1))] : [])
        .child(gp.row().absolute().inset(0).bottom(sink).justifyCenter().child(sign))
        .hover(look => look.opacity(0.93)).active(look => look.top(sink).bottom(-sink)).onPress(!locked && act, { joins }));
  }
  const keyBed: Instruments["keyBed"] = (keys, width, height) => {
    const room = width - 6 - 2 * (keys.length - 1), even = room / keys.length;
    const needs = keys.map(([, label]) => typeof label === "string" ? needed(label) : height - 6), spare = needs.reduce((left, need) => left - need, room) / keys.length;
    const cells = needs.map(need => spare < 0 || Math.max(...needs) <= even ? even : need + spare);
    return gp.div().relative().size(width, height)
      .child(wide(7, height, (draw, width, radius) => draw.rect(0, 0, width, height, { radius, fill: linear("#727b7e", "#ffffff") })))
      .child(gp.div().absolute().inset(1).rounded(6).bg(bed))
      .child(gp.div().flex().gap(2).absolute().left(3).right(3).top(2).bottom(4)
        .children(keys.map((item, i) => key(item, cells[i], height - 6).flex1().grow(cells[i]).minWidth(0))));
  };
  const springKeys: Instruments["springKeys"] = (keys, { width = fieldSize.width, height = 34 } = {}) => ui.fill({ width, height }, keyBed(keys, width, height).sizeFull());

  const signs = {
    choose: ({ path }: Tools, x: number, y: number, color: string) => path(`M${x - 4} ${y - 2}l4 4 4-4`, color, 1.7),
    folder: ({ path }: Tools, x: number, y: number, color: string) => path(`M${x - 5.75} ${y + 4.1}v-8.2q0-1 1-1h2.9l1.5 1.7h5.1q1 0 1 1v6.5q0 1-1 1h-9.5q-1 0-1-1z`, color, 1.5),
    again: ({ path }: Tools, x: number, y: number, color: string) => path(`M${x + 4.6} ${y - 2.3}a5 5 0 1 0 .4 3.2m-.1-6.4v3.6h-3.6`, color, 1.7),
  };
  const sideKey = (press: Press, height: number) =>
    key([press, signs[press.type === "action" ? "again" : press.type === "device" || press.type === "channel" ? "choose" : "folder"], false, { tone: "gray" }], 24, height - 6).absolute().right(3).top(3).size(24, height - 6).build(24, height - 6);

  const squares = Array.from({ length: 48 }, (_, i) => Number([1, 2, 5][i % 3] + "e" + (Math.floor(i / 3) - 6)));
  const ruling: Instruments["ruling"] = (chosen, need = 0) => {
    const fit = squares.filter(n => n >= need * (1 - 1e-9)), sizes = fit.length ? fit : squares.slice(-1);
    return { square: sizes.find(n => n >= chosen) ?? sizes[sizes.length - 1], squares: sizes };
  };
  const magnifier = (closer: boolean) => ({ draw, line }: Tools, x: number, y: number, color: string) => {
    const [u, v] = [x - 1.5, y - 1.2];
    line(u + 4, v + 4, u + 8, v + 7.6, color, 2.4);
    draw.circle(u, v, 5.6, { stroke: color, strokeWidth: 1.4, fill: "#ffffff90" });
    line(u - 2.6, v, u + 2.6, v, color, 1.4);
    if (closer) line(u, v - 2.6, u, v + 2.6, color, 1.4);
  };
  const zoomKeys = (square: number, sizes: Numbers = squares) =>
    ([1, -1] as const).map((by): Key => [ui.step("square", sizes, by, square), magnifier(by < 0), by < 0 ? !(square > sizes[0]) : !(square < sizes[sizes.length - 1])]);
  const zoomBed: Instruments["zoomBed"] = (square, sizes) => keyBed(zoomKeys(square, sizes), 54, 28).absolute();

  return { key, keyBed, springKeys, sideKey, squares, ruling, zoomKeys, zoomBed };
}
