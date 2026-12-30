function recordKey(port: string, x: number, y: number, on: boolean, down: boolean, press?: (held: boolean) => void) {
  const cap = 23, r = cap + 8;
  const key = (x: number, y: number) => instruments.face(2 * r, 2 * r, p => {
    const x = r, y = r;
    const { draw } = p, { linear } = gp, lift = instruments.travel("pressed", down ? 1 : 5, down ? 85 : 215), top = y - lift;
    p.disc(x, y, cap + 7, "steel");
    draw.circle(x, y, cap + 2, { fill: "#0b0c0b" });
    draw.circle(x, y, cap, { fill: "#6e120e", shadow: { y: lift, blur: lift + 2, color: "#150500b0" } });
    draw.circle(x, top, cap, { fill: on ? linear("#ff9a80", "#ff3a22") : linear("#e9503e", "#a81a10"), stroke: "#8c1509" });
    draw.circle(x, top, cap - 2, { fill: on ? linear("#ff6a4a", "#ff2c14") : linear("#cf2f20", "#b51c10") });
    if (on) draw.rect(x - 6.5, top - 6.5, 13, 13, { radius: 2, fill: "#ffffff" });
    else draw.circle(x, top, 7.5, { fill: "#ffffff" });
  }).absolute().left(x - r).top(y - r).size(2 * r).onDrag(({ held }) => press ? press(held) : { [port + "Pressed"]: held }).cursor("pointer");
  return Object.assign(key(x, y), { button: { port, make: (width: number) => ({ width, height: 2 * r, root: gp.div().relative().size(width, 2 * r).child(key(width / 2, r)) as Element }) } });
}
