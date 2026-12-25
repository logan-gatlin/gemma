function pictures() {
  const rim = 5, size = { width: 266, height: 154 };

  function complain(p, text, width = p.width, height = p.height, x = 0) {
    const type = 13, leading = 17, most = Math.max(1, Math.min(5, Math.floor((height - 8) / leading)));
    const broken = room => text.split("\n")[0].split(" ").reduce((lines, word) => {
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
    const wide = Math.min(width - 12, type * Math.max(...shown.map(line => instruments.measure(line))) + 18), tall = leading * shown.length + 10;
    const glass = y => gp.blend("#101c20", "#1b3031", y / height), top = (height - tall) / 2;
    p.draw.rect(x + (width - wide) / 2, top, wide, tall, { radius: 4, fill: gp.linear(glass(top), glass(top + tall)) });
    shown.forEach((line, i) => p.text(x + width / 2, height / 2 + 5 + leading * (i - (shown.length - 1) / 2), line, instruments.red, type, "middle", width - 16));
  }

  const extent = (picture, gray = false) => picture && (gray && picture.texture.format.startsWith("rgba") ? "Brightness of " : "") +
    picture.texture.width + " × " + picture.texture.height;

  function faultOf(picture) {
    const media = globalThis[Symbol.for("gemma.media")];
    return picture ? media.mediaError(picture) : media.nodeError();
  }

  function attempt(make) {
    try {
      return make();
    } catch (fault) {
      if (typeof fault !== "string") throw fault;
      return { fault };
    }
  }

  function picturePanel(picture, {
    width = size.width, height = size.height, sized = false, foot = sized ? 14 : 0, note = "—", frame, under, paint, grips = [], fault = faultOf(picture),
  } = {}) {
    const room = height - foot, box = frame?.box ?? [rim, rim, width - 2 * rim, room - 2 * rim];
    return ui.fixed(width, height, instruments.face(width, height, p => {
      p.well(0, 0, width, height);
      if (fault) complain(p, fault, width, room);
      else {
        under?.(p);
        if (picture) p.picture(picture, ...box, { backed: true });
        else if (frame) p.draw.checks(...box, 8);
        else p.note(note, { y: room / 2 });
      }
      if (sized && picture) p.text(width - 10, height - 7.5, extent(picture), instruments.low, 11, "end");
      if (!fault) paint?.(p);
    }).children(fault ? [] : grips));
  }

  return { picturePanel, complain, faultOf, attempt, extent };
}
