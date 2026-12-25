function reels() {
  const rim = 10, chalk = "#f3f8ef", cap = 23;

  function around(position, length, loop) {
    if (!loop || position === null || !(length > 0)) return position;
    const rest = position % length;
    return rest < 0 ? rest + length : rest;
  }

  function clock(seconds) {
    const tenths = Math.round(seconds * 10), pair = n => String(n).padStart(2, "0");
    const [hours, minutes, rest] = [Math.floor(tenths / 36000), Math.floor(tenths / 600) % 60, `${pair(Math.floor(tenths / 10) % 60)}.${tenths % 10}`];
    return hours ? `${hours}:${pair(minutes)}:${rest}` : `${minutes}:${rest}`;
  }

  function reelFoot(p, { width, base, seconds, at }) {
    if (seconds === undefined) return;
    const { low } = instruments, length = clock(seconds), end = width - rim - 11 * instruments.measure("/" + length) - 6;
    p.text(width - rim, base, length, low, 11, "end");
    if (at === null) return;
    p.text(end, base, clock(Math.max(0, Math.min(seconds, at))), chalk, 11, "end");
    p.text(end + 3, base, "/", low, 11, "start");
  }

  function recordKey(p, x, y, on, down) {
    const { draw } = p, { linear } = gp, lift = instruments.travel("pressed", down ? 1 : 5, down ? 85 : 215), top = y - lift;
    p.disc(x, y, cap + 7, "steel");
    draw.circle(x, y, cap + 2, { fill: "#0b0c0b" });
    draw.circle(x, y, cap, { fill: "#6e120e", shadow: { y: lift, blur: lift + 2, color: "#150500b0" } });
    draw.circle(x, top, cap, { fill: on ? linear("#ff9a80", "#ff3a22") : linear("#e9503e", "#a81a10"), stroke: "#8c1509" });
    draw.circle(x, top, cap - 2, { fill: on ? linear("#ff6a4a", "#ff2c14") : linear("#cf2f20", "#b51c10") });
    if (on) draw.rect(x - 6.5, top - 6.5, 13, 13, { radius: 2, fill: "#ffffff" });
    else draw.circle(x, top, 7.5, { fill: "#ffffff" });
  }

  const recordSpot = (x, y) => gp.div().absolute().left(x - cap - 4).top(y - cap - 8).size(2 * cap + 8, 2 * cap + 12).cursor("pointer");

  return { around, clock, recordKey, recordSpot, reelFoot };
}
