function pianoKeys(width: number, held: Iterable<number>, color?: string) {
  const { keys, least, most, rim, high, short, half, keyWidth } = current().keyboard, lit = new Set(held), key = keyWidth(width);
  const face = instruments.face(width, high, p => {
    const { draw } = p, free = (sets?: Sets) => sets && Object.keys(sets).some(name => !currentCard().wired(name));
    const play = face.data.drag || free(face.hands?.drag);
    const ink = color ?? (play || free(face.hands?.press) ? instruments.amber : instruments.mint);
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
  }) as Element;
  return face.size(width, high);
}

function pianos() {
  const { high, keyAt, noteName } = current().keyboard;
  const piano: Instruments["piano"] = (width, lit, { ink = instruments.amber, play, idle } = {}) => {
    const face = pianoKeys(width, lit, ink);
    if (idle) face.opacity(0.4);
    return ui.fixed(width, high, play ? face.cursor("pointer").onDrag(play, { follows: true }) : face);
  };

  return { piano, keyAt, noteName };
}
