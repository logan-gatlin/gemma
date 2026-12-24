function reels() {
  const rim = 10, chalk = "#f3f8ef";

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

  return { around, reelFoot };
}
