function pictures() {
  const type = 13, leading = 17;

  function wrapped(text: string, width: number, height: number) {
    const most = Math.max(1, Math.min(5, Math.floor((height - 8) / leading)));
    const broken = (room: number) => text.split("\n")[0].split(" ").reduce<string[]>((lines, word) => {
      const line = lines.at(-1) && lines.at(-1) + " " + word;
      return line && type * instruments.measure(line) <= room ? lines.with(-1, line) : [...lines, word];
    }, []);
    let lines = width < 120 ? ["Failed"] : broken(width - 20);
    for (let room = width - 40; width >= 120 && lines.length > 1 && room > width / 3; room -= 20) {
      const even = broken(room);
      if (even.length > lines.length) break;
      lines = even;
    }
    const shown = lines.slice(0, most);
    if (shown.length < lines.length) shown[most - 1] += " …";
    return shown;
  }

  const write = (p: Tools, lines: readonly string[], width: number, height: number, x: number, color: string) =>
    lines.forEach((line, i) => p.text(line, x + width / 2, height / 2 + 5 + leading * (i - (lines.length - 1) / 2), color, type, "middle", width - 16));

  const complain = (p: Tools, text: string, width = p.width, height = p.height, x = 0) => {
    const shown = wrapped(text, width, height);
    const wide = Math.min(width - 12, type * Math.max(...shown.map(line => instruments.measure(line))) + 18), tall = leading * shown.length + 10;
    const glass = (y: number) => gp.blend("#101c20", "#1b3031", y / height), top = (height - tall) / 2;
    p.draw.rect(x + (width - wide) / 2, top, wide, tall, { radius: 4, fill: gp.linear(glass(top), glass(top + tall)) });
    write(p, shown, width, height, x, instruments.red);
  };

  function waits(p: Tools, y: number, room: number, color: string) {
    const words = room >= 120 && p.height >= 50 && Math.abs(y - p.height / 2) < 12 ? media().nodeWaits() : null;
    if (words) write(p, wrapped(words, room + 16, 2 * y), p.width, 2 * y, 0, color);
    return !!words;
  }

  return { complain, waits };
}
