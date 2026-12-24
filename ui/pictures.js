function pictures() {
  const rim = 4, size = { width: 266, height: 154 }, check = 8;

  function complain(p, text, width, height) {
    const found = /\berror: ([^\n]+)/.exec(text)?.[1];
    const words = (found ?? text.split("\n")[0].replace(/^((\w*Error|texture|WGSL): )+/, "")).split(/\s+/);
    const lines = [""], letters = Math.floor((width - 24) / 6.6), most = Math.max(1, Math.min(5, Math.floor((height - 8) / 17)));
    if (letters < 12) lines[0] = "Failed";
    else for (const word of words) {
      const line = lines.at(-1);
      if (line && line.length + word.length >= letters) lines.push(word);
      else lines[lines.length - 1] = line ? line + " " + word : word;
    }
    const shown = lines.slice(0, most);
    if (shown.length < lines.length) shown[most - 1] += " …";
    shown.forEach((line, i) => p.text(width / 2, height / 2 + 5 + 17 * (i - (shown.length - 1) / 2), line, "#ff9386", 13, "middle", width - 16));
  }

  function checks(p, left, top, right, bottom) {
    if (right <= left || bottom <= top) return;
    let odd = "";
    for (let y = top, row = 0; y < bottom; y += check, row ^= 1)
      for (let x = left + row * check; x < right; x += 2 * check)
        odd += `M${x} ${y}H${Math.min(right, x + check)}V${Math.min(bottom, y + check)}H${x}Z`;
    p.draw.rect(left, top, right - left, bottom - top, { fill: "#e9ebeb" });
    p.draw.path(odd, { fill: "#969fa2" });
  }

  function picturePanel(picture, empty, { width = size.width, height = size.height, fault = picture && globalThis[Symbol.for("gemma.core")].mediaError(picture) } = {}) {
    const shown = !fault && picture?.texture, scale = shown && Math.min((width - 2 * rim) / shown.width, (height - 2 * rim) / shown.height);
    const [w, h] = shown ? [shown.width, shown.height].map(n => Math.max(1, Math.round(n * scale))) : [];
    const left = Math.floor((width - w) / 2), top = Math.floor((height - h) / 2);
    const glass = gp.div().sizeFull().relative().child(instruments.face(width, height, p => {
      p.well(0, 0, width, height);
      if (fault) complain(p, fault, width, height);
      else if (!shown) p.text(width / 2, height / 2 + 5, empty, instruments.low, 13, "middle", width - 16);
      else if (shown.format === "rgba8") checks(p, left + 1, top + 1, left + w - 1, top + h - 1);
    }).absolute().inset(0));
    if (shown) glass.child(gp.image(picture, { width: w, height: h }).absolute().left(left).top(top).size(w, h));
    return ui.fixed(width, height, glass);
  }
  picturePanel.room = [size.width - 2 * rim, size.height - 2 * rim];

  return { picturePanel, complain };
}
