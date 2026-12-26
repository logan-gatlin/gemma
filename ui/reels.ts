function reels() {
  const rim = 10, chalk = "#f3f8ef", cap = 23;

  const reelFoot: Instruments["reelFoot"] = (p, { width, base, seconds, at }) => {
    if (seconds === undefined) return;
    const { low } = instruments, length = clockText(seconds, 1), end = width - rim - 11 * instruments.measure("/" + length) - 6;
    p.text(length, width - rim, base, low, 11, "end");
    if (at === null) return;
    p.text(clockText(Math.max(0, Math.min(seconds, at)), 1), end, base, chalk, 11, "end");
    p.text("/", end + 3, base, low, 11, "start");
  };

  const recordKey: Instruments["recordKey"] = (p, x, y, on, down) => {
    const { draw } = p, { linear } = gp, lift = instruments.travel("pressed", down ? 1 : 5, down ? 85 : 215), top = y - lift;
    p.disc(x, y, cap + 7, "steel");
    draw.circle(x, y, cap + 2, { fill: "#0b0c0b" });
    draw.circle(x, y, cap, { fill: "#6e120e", shadow: { y: lift, blur: lift + 2, color: "#150500b0" } });
    draw.circle(x, top, cap, { fill: on ? linear("#ff9a80", "#ff3a22") : linear("#e9503e", "#a81a10"), stroke: "#8c1509" });
    draw.circle(x, top, cap - 2, { fill: on ? linear("#ff6a4a", "#ff2c14") : linear("#cf2f20", "#b51c10") });
    if (on) draw.rect(x - 6.5, top - 6.5, 13, 13, { radius: 2, fill: "#ffffff" });
    else draw.circle(x, top, 7.5, { fill: "#ffffff" });
  };

  const recordSpot: Instruments["recordSpot"] = (x, y) => gp.div().absolute().left(x - cap - 4).top(y - cap - 8).size(2 * cap + 8, 2 * cap + 12);

  return { recordKey, recordSpot, reelFoot };
}
