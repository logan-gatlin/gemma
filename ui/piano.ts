function pianos() {
  const names = ["C", "C♯", "D", "D♯", "E", "F", "F♯", "G", "G♯", "A", "A♯", "B"], least = 21, most = 108, rim = 2, high = 42, short = 26;
  const places = [0, 1, 1, 2, 2, 3, 4, 4, 5, 5, 6, 6];
  const keys = Array.from({ length: most - least + 1 }, (_, i) => {
    const pitch = least + i, step = pitch % 12;
    return { pitch, black: names[step].length > 1, at: Math.floor(pitch / 12) * 7 + places[step] - 12 };
  });
  const whites = keys.filter(key => !key.black), half = 0.35;

  const noteName: Instruments["noteName"] = pitch => names[(pitch % 12 + 12) % 12] + (Math.floor(pitch / 12) - 1);

  const piano: Instruments["piano"] = (width, lit, { ink = instruments.amber, play, idle } = {}) => {
    const key = (width - 2 * rim) / whites.length;
    const face = instruments.face(width, high, p => {
      const { draw } = p;
      draw.rect(0, 0, width, high, { radius: 4, fill: "#14191b" });
      for (const dark of [false, true])
        for (const { pitch, black, at } of keys) {
          if (black !== dark) continue;
          const on = lit.has(pitch);
          if (black) draw.rect(rim + (at - half) * key, 3, 2 * half * key, short - 3, { radius: 0.6, fill: on ? ink : "#1b2123" });
          else draw.rect(rim + at * key + 0.2, 3, key - 0.4, high - 6, { radius: 0.8, fill: on ? ink : "#f2efe2" });
        }
      if (play) for (const { pitch, at, black } of keys) if (lit.has(pitch)) p.ways(rim + (at + (black ? 0 : 0.5)) * key, black ? 14 : 33, half * key, ink);
      const beyond: readonly (readonly [boolean, number, number])[] = [[Math.min(...lit) < least, 9, Math.PI], [Math.max(...lit) > most, width - 9, 0]];
      for (const [seen, x, way] of beyond) if (seen) p.head(x, 33, way, ink);
    });
    if (idle) face.opacity(0.4);
    return ui.fixed(width, high, play ? face.cursor("pointer").onDrag(play, { follows: true }) : face);
  };

  const keyAt: Instruments["keyAt"] = (x, y, width) => {
    const at = (x - rim) / (width - 2 * rim) * whites.length;
    const black = y < short ? keys.find(key => key.black && Math.abs(key.at - at) < half) : undefined;
    return (black ?? whites[Math.max(0, Math.min(whites.length - 1, Math.floor(at)))]).pitch;
  };

  return { piano, keyAt, noteName };
}
