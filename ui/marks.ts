const byte = (n: number) => Math.round(255 * Math.max(0, Math.min(1, n))).toString(16).padStart(2, "0");
const channel = (color: string, i: number) => parseInt(color.slice(1 + 2 * i, 3 + 2 * i), 16);

function roundUp(n: number, steps: readonly number[] = [1, 2, 5]) {
  const power = 10 ** Math.floor(Math.log10(n) + 1e-9), digit = n / power;
  return Number((power * (steps.find(step => digit <= step * (1 + 1e-9)) ?? 10)).toPrecision(2));
}

const marks = {
  round: (n): number => Math.round(n * 100) / 100,
  point: ([x, y]): string => marks.round(x) + " " + marks.round(y),
  trail: (points, closed?): string => "M" + points.map(marks.point).join("L") + (closed === true ? "Z" : ""),
  oval([x, y], across, up = across): string {
    const half = (way: number) => `a${marks.point([across, up])} 0 0 1 ${marks.round(way * across)} 0`;
    return `M${marks.point([x - across, y])}${half(2)}${half(-2)}Z`;
  },
  hex: (channels): string => "#" + (channels as Numbers).map(byte).join(""),
  fade: (color, share): string => color + byte(share),
  blend: (from, to, share): string => marks.hex([0, 1, 2].map(i => (channel(from, i) * (1 - share) + channel(to, i) * share) / 255)),
  roundUp,
} satisfies Pick<Surfaces, "round" | "point" | "trail" | "oval" | "hex" | "fade" | "blend" | "roundUp">;
