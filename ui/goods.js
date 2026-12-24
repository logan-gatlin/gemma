function goods() {
  const card = "#fbfaf4", print = "#23211c", shade = "#0b1013";
  const see = opacity => Math.round(255 * opacity).toString(16).padStart(2, "0");
  const isColor = value => Array.isArray(value) && (value.length === 3 || value.length === 4) &&
    value.every(n => Number.isFinite(n) && n >= 0 && n <= 1);
  const measure = text => Array.from(text).reduce((sum, c) => sum + (".,-'\"".includes(c) ? 0.32 : 0.62), 0);

  function caption(value, digits = 3, bare = false, letters = 5) {
    if (Array.isArray(value) && value.length <= 4 && value.every(Number.isFinite)) {
      const items = value.map(n => caption(n, digits, bare)).join(",");
      if (items.length <= 5 + letters) return "[" + items + "]";
    }
    if (typeof value === "string" && value) return instruments.short(value, letters).slice(1, -1);
    if (!Number.isFinite(value)) return instruments.short(value, letters);
    const size = Math.abs(value);
    if (size && (size >= 1e5 || size < 1e-3)) return value.toExponential(digits - 1).replace(/\.?0*e\+?/, "e");
    const text = String(Number(value.toPrecision(Math.max(digits, String(Math.floor(size)).length))));
    return bare ? text.replace(/^(-?)0\./, "$1.") : text;
  }

  function chipWidth(list) {
    const first = list?.find(value => value !== null);
    return typeof first === "string" || Array.isArray(first) && !isColor(first) ? 52 : 34;
  }

  const styles = [[6, false, 12], [4, false, 8], [3, false, 5], [3, true, 3], [2, true, 2]];
  function fit(values, width, most) {
    let found;
    for (const style of styles) {
      const names = values.map(value => caption(value, ...style));
      const size = Math.min(most, width / Math.max(1, ...names.map(measure)));
      if (!found || size > found.size) found = { names, size };
      if (size >= 0.8 * most) break;
    }
    return found;
  }

  function tray(width, height, items, back, front) {
    const colored = items.every(({ value }) => value == null || isColor(value));
    const plain = items.filter(({ value }) => value != null && !value.texture && !(colored && isColor(value)));
    const prints = new Map();
    for (const group of Map.groupBy(plain, item => item.width).values()) {
      const { names, size } = fit(group.map(({ value }) => value), group[0].width - 6, 0.5 * group[0].height);
      group.forEach((item, i) => prints.set(item, [names[i], size]));
    }
    const root = gp.div().sizeFull().relative().overflowHidden().child(instruments.face(width, height, p => {
      const { draw, text } = p;
      back(p);
      for (const item of items) {
        const { value, x, y, width: w, height: h, opacity = 1, lift = 1 } = item, alpha = see(opacity);
        const box = [x - w / 2, y - h / 2, w, h];
        if (value == null) {
          draw.rect(...box, { radius: 3, stroke: "#a3b1b5" + alpha, strokeWidth: 1.2 });
          text(x, y + 4, "—", "#a3b1b5" + alpha, 12);
          continue;
        }
        const color = colored && isColor(value) && gp.linear(instruments.colorHex(value) + alpha, instruments.colorHex(value) + alpha);
        draw.rect(...box, { radius: 3, fill: color || card + alpha, shadow: { y: lift, blur: 1 + lift, color: shade + see(0.55 * opacity) } });
        if (color) draw.rect(x - w / 2 + 0.5, y - h / 2 + 0.5, w - 1, h - 1, { radius: 2.5, stroke: "#ffffff" + see(0.45 * opacity), strokeWidth: 1 });
        if (!prints.has(item)) continue;
        const [name, size] = prints.get(item);
        text(x, y + 0.36 * size, name, print + alpha, size, "middle", w - 2);
      }
    }).absolute().inset(0));
    for (const { value, x, y, width: w, height: h, opacity = 1 } of items) {
      if (!value?.texture || globalThis[Symbol.for("gemma.core")].mediaError(value)) continue;
      const scale = Math.min((w - 4) / value.texture.width, (h - 4) / value.texture.height);
      const [across, down] = [value.texture.width, value.texture.height].map(n => Math.max(1, n * scale));
      const nominal = 64 / Math.max(value.texture.width, value.texture.height);
      root.child(gp.image(value, { width: Math.max(1, Math.round(value.texture.width * nominal)), height: Math.max(1, Math.round(value.texture.height * nominal)) })
        .absolute().left(x - across / 2).top(y - down / 2).size(across, down).opacity(opacity));
    }
    if (front) root.child(instruments.face(width, height, front).absolute().inset(0));
    return root;
  }

  return { caption, measure, chipWidth, tray };
}
