function pictures() {
  const rim = 5, size = { width: 266, height: 154 };

  function complain(p, text, width, height) {
    const lines = [""], type = 13, leading = 17, most = Math.max(1, Math.min(5, Math.floor((height - 8) / leading)));
    if (width < 120) lines[0] = "Failed";
    else for (const word of text.split("\n")[0].split(" ")) {
      const line = lines.at(-1);
      if (line && type * instruments.measure(line + " " + word) > width - 20) lines.push(word);
      else lines[lines.length - 1] = line ? line + " " + word : word;
    }
    const shown = lines.slice(0, most);
    if (shown.length < lines.length) shown[most - 1] += " …";
    const wide = Math.min(width - 12, type * Math.max(...shown.map(line => instruments.measure(line))) + 18), tall = leading * shown.length + 10;
    const glass = y => gp.blend("#101c20", "#1b3031", y / height), top = (height - tall) / 2;
    p.draw.rect((width - wide) / 2, top, wide, tall, { radius: 4, fill: gp.linear(glass(top), glass(top + tall)) });
    shown.forEach((line, i) => p.text(width / 2, height / 2 + 5 + leading * (i - (shown.length - 1) / 2), line, instruments.red, type, "middle", width - 16));
  }

  const extent = (picture, gray = false) => picture && (gray && picture.texture.format.startsWith("rgba") ? "Brightness of " : "") +
    picture.texture.width + " × " + picture.texture.height;

  function picturePanel(picture, {
    note = "—", width = size.width, height = size.height, sized = false, foot = sized ? 14 : 0, paint, grips = [], fault = picture && globalThis[Symbol.for("gemma.core")].mediaError(picture),
  } = {}) {
    const room = height - foot;
    return ui.fixed(width, height, instruments.face(width, height, p => {
      p.well(0, 0, width, height);
      if (fault) complain(p, fault, width, room);
      else if (picture) p.picture(picture, rim, rim, width - 2 * rim, room - 2 * rim, { backed: true });
      else p.note(note, { y: room / 2 });
      if (sized && picture) p.text(width - 10, height - 7.5, extent(picture), instruments.low, 11, "end");
      if (!fault) paint?.(p);
    }).children(fault ? [] : grips));
  }

  return { picturePanel, complain, extent };
}
