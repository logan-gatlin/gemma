const nodeCorners = Object.freeze({ display: 8, control: 4, detail: 2 });

const portLabel = Object.freeze({
  size: 11.5, line: 13, weight: 500, ink: 0x424b50, lit: 0x105ea2, gap: 4, room: 72, fade: [0.2, 0.4],
});

const theme = Object.freeze({
  primary: { fill: "#75baff", hover: "#98ccff", ink: "#101216" },
  secondary: { fill: "#2d333e", hover: "#404957", ink: "#f1f4fa" },
  idle: { fill: "#171b22", hover: "#252c36", ink: "#bac4d2" },
  surface: "#14181f",
  muted: "#a1a9b9",
});

function buttonColors(fill = "primary") {
  if (fill === "primary" || fill === "secondary") return theme[fill];
  if (typeof fill !== "string" || !/^#[0-9a-f]{6}$/i.test(fill))
    throw TypeError("Expected button color primary, secondary or #RRGGBB");
  const channels = fill
    .slice(1)
    .match(/../g)
    .map(n => parseInt(n, 16));
  const light = rgb =>
    rgb.reduce((sum, c, i) => {
      const v = c / 255;
      return sum + [0.2126, 0.7152, 0.0722][i] * (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4);
    }, 0);
  const ink = rgb => (light(rgb) > 0.179 ? "#000000" : "#ffffff");
  const tint = (level, alpha) => channels.map(c => Math.round(c + ((level - c) * alpha) / 255));
  const brighter = tint(255, 48);
  const hover = ink(brighter) !== ink(channels) || light(channels) > 0.75 ? tint(0, 32) : brighter;
  return { fill, ink: ink(channels), hover: "#" + hover.map(n => n.toString(16).padStart(2, "0")).join("") };
}
