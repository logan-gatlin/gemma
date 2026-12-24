function pictures() {
  const rim = 5, foot = 14, size = { width: 266, height: 154 };

  function complain(p, text, width, height) {
    const found = /\berror: ([^\n]+)/.exec(text)?.[1] ?? text.split("\n")[0].replace(/^((\w*Error|texture|WGSL): )+/, "");
    const lines = [""], type = 13, leading = 17, most = Math.max(1, Math.min(5, Math.floor((height - 8) / leading)));
    if (width < 120) lines[0] = "Failed";
    else for (const word of found.split(/\s+/)) {
      const line = lines.at(-1);
      if (line && type * instruments.measure(line + " " + word) > width - 20) lines.push(word);
      else lines[lines.length - 1] = line ? line + " " + word : word;
    }
    const shown = lines.slice(0, most);
    if (shown.length < lines.length) shown[most - 1] += " …";
    shown.forEach((line, i) => p.text(width / 2, height / 2 + 5 + leading * (i - (shown.length - 1) / 2), line, instruments.red, type, "middle", width - 16));
  }

  const extent = (picture, gray = false) => picture && (gray && picture.texture.format.startsWith("rgba") ? "Brightness of " : "") +
    picture.texture.width + " × " + picture.texture.height;

  function picturePanel(picture, note, {
    width = size.width, height = size.height, name, sized = false, fault = picture && globalThis[Symbol.for("gemma.core")].mediaError(picture),
  } = {}) {
    const { low, mint, dim } = instruments, room = height - (sized ? foot : 0), base = height - 7.5;
    return ui.fixed(width, height, instruments.face(width, height, p => {
      p.well(0, 0, width, height);
      if (fault) complain(p, fault, width, room);
      else if (picture) p.picture(picture, rim, rim, width - 2 * rim, room - 2 * rim, { backed: true });
      else p.text(width / 2, room / 2 + 5, note, note === "—" ? dim : low, 13, "middle", width - 16);
      if (name) p.text(10, base, name, picture ? mint : low, 11, "start", width - (picture ? 90 : 20));
      if (sized && picture) p.text(width - 10, base, extent(picture), low, 11, "end");
    }));
  }

  return { picturePanel, extent };
}
