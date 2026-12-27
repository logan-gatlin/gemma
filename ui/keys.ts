type Tone = readonly [from: string, to: string, edge: string, side: string, ink: string];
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
  const wide = (radius: number, height: number, paint: (draw: Paper, width: number, radius: number) => void) =>
    gp.canvas(({ draw, width }) => paint(draw, width, radius), { width: 2 * radius, height }).absolute().inset(0);
  const capped = (tone: Tone, height: number, down?: boolean) => wide(corners.control, height, (draw, width, radius) => cap(draw, [0, 0, width, height], radius, tone, down));
  const signs = {
    choose: ({ path }: Tools, x: number, y: number, color: string) => path(`M${x - 4} ${y - 2}l4 4 4-4`, color, 1.7),
    folder: ({ path }: Tools, x: number, y: number, color: string) => path(`M${x - 5.75} ${y + 4.1}v-8.2q0-1 1-1h2.9l1.5 1.7h5.1q1 0 1 1v6.5q0 1-1 1h-9.5q-1 0-1-1z`, color, 1.5),
    again: ({ path }: Tools, x: number, y: number, color: string) => path(`M${x + 4.6} ${y - 2.3}a5 5 0 1 0 .4 3.2m-.1-6.4v3.6h-3.6`, color, 1.7),
  };
  function sideKey(press: Press, height: number) {
    const high = height - 6, size = high - sink;
    const sign = signs[press.type === "action" ? "again" : press.type === "device" || press.type === "channel" ? "choose" : "folder"];
    const symbol = instruments.face(24, size, p => sign(p, 12, size / 2, keyTones.gray[4])).size(24, size).shrink(0);
    return gp.div().absolute().right(3).top(3).size(24, high).overflowHidden().rounded(corners.control).bg(bed)
      .child(gp.div().absolute().inset(0).child(capped(keyTones.gray, high))
        .child(gp.row().absolute().inset(0).bottom(sink).justifyCenter().child(symbol))
        .hover(look => look.opacity(0.93)).active(look => look.top(sink).bottom(-sink)).onPress(press)).build(24, high);
  }
  return { sideKey };
}
