function goods() {
  const card = "#fbfaf4", print = "#23211c", shade = "#0b1013";
  const [core, media] = ["core", "media"].map(name => () => globalThis[Symbol.for("gemma." + name)]);
  const colored = shape => shape !== undefined && core().members(shape).some(({ name }) => name === "color");
  const isColor = (value, shape) => Array.isArray(value) && colored(shape);
  const broken = value => !!value?.texture && core().mediaError(value) !== null;
  const pictured = value => !!value?.texture && !broken(value);
  const isVector = value => Array.isArray(value) && value.length > 1 && value.length < 5 && value.every(Number.isFinite);
  const widths = [[/[ .,:;!'`ijlJ()[\]-]/, 0.34], [/[frtI{}/\\_?"°]/, 0.48], [/[\d+=<>$~^]/, 0.58], [/[mwMW@%]|[^\0-\u10ff]/, 0.98], [/[A-Z&]/, 0.76]];
  const spans = new Map(), span = c => widths.find(([kind]) => kind.test(c))?.[1] ?? 0.64;
  function measure(text) {
    let sum = 0;
    for (const c of String(text)) {
      if (!spans.has(c)) spans.set(c, span(c));
      sum += spans.get(c);
    }
    return sum;
  }

  function figure(n, digits, bare, whole) {
    const size = Math.abs(n), long = size >= 1e15 || String(Math.floor(size)).length > Math.max(5, whole);
    if (size && (long || size < 1e-3)) return exponent(n, digits - 1);
    const text = String(Number(n.toPrecision(Math.max(digits, String(Math.floor(size)).length))));
    return bare ? text.replace(/^(-?)0\./, "$1.") : text;
  }

  function thing(value, shape = "any") {
    const holds = ({ fields }) => fields && Object.keys(fields).every(key => fields[key].optional || Object.hasOwn(value, key));
    const name = value.texture ? "image" : value.mesh ? "mesh" : value.sound ? "sound" : core().members(shape).find(holds)?.name ?? "value";
    return name[0].toUpperCase() + name.slice(1);
  }

  const textIn = record => Object.values(record).find(value => typeof value === "string" && value.trim());
  function gist(record, style) {
    const text = textIn(record);
    if (text) return caption(text, style);
    const [key, value] = Object.entries(record).find(([, value]) => value != null && typeof value !== "object") ?? [];
    return key && caption(key, { letters: 8 }) + " " + caption(value, style);
  }
  function lead(value, shape) {
    if (!value || typeof value !== "object" || Array.isArray(value) || broken(value) || thing(value, shape) !== "Value" || textIn(value)) return { value, shape };
    const { fields = {} } = core().members(shape ?? "any").find(({ fields }) => fields) ?? {}, kind = key => fields[key]?.optional ?? fields[key];
    const key = Object.keys(value).find(key => value[key] && (isColor(value[key], kind(key)) || pictured(value[key]) || heard(value[key])));
    return key ? { value: value[key], shape: kind(key) } : { value, shape };
  }

  const signs = { "\n": "↵", "\t": "⇥", " ": "␣" };
  const legible = text => (text.length > 600 ? text.slice(0, 300) + text.slice(-300) : text).replaceAll(/\r\n?/g, "\n").replaceAll(/[\n\t]|^ +| +$/g, blanks => signs[blanks[0]].repeat(blanks.length))
    .replaceAll(/[\u0000-\u001f\ufffe\uffff]/gu, "�").toWellFormed();

  function caption(value, { digits = 3, bare = false, letters = 5, whole = letters, shape } = {}) {
    if (value == null) return "—";
    if (typeof value === "boolean") return value ? "True" : "False";
    if (typeof value === "number") return figure(value, digits, bare, whole);
    if (typeof value === "string") {
      const chars = Array.from(legible(value));
      return chars.slice(0, letters).join("") + (chars.length > letters ? "…" : "") || "“”";
    }
    const roomy = letters > 24, part = value => caption(value, { digits, bare, whole, letters: 12 });
    if (!Array.isArray(value)) {
      const name = broken(value) ? "Failed" : thing(value, shape);
      if (name !== "Value") return name;
      return (roomy ? Object.entries(value).slice(0, 12).map(([key, value]) => key + " " + part(value)).join(", ") : gist(value, { digits, bare, whole, letters })) || name;
    }
    const told = isVector(value) || roomy && value.length && value.length < 13 && value.every(item => item === null || typeof item !== "object");
    return told ? value.map(part).join(", ") : core().plural(value.length, "item");
  }

  const heard = value => value?.sound !== undefined;
  function ripple({ voice }) {
    const own = Array.from(voice).reduce((sum, letter) => (31 * sum + letter.charCodeAt()) % 9973, 0);
    const part = k => (own * k) % 1, [a, b, c] = [part(0.618034), part(0.754878), part(0.56984)];
    return t => 0.8 * Math.sqrt(Math.sin(Math.PI * t)) *
      (0.6 * Math.sin(2 * Math.PI * ((2.2 + 2.6 * b) * t + a)) + 0.4 * Math.sin(2 * Math.PI * ((8 + 5 * c) * t + b)));
  }

  function chipWidth(list, kind) {
    const { value: first, shape } = lead(list?.find(value => value !== null), kind);
    return typeof first === "string" || typeof first === "object" && !first?.texture && !heard(first) && !isColor(first, shape) ? 52 : 34;
  }

  const styles = [[6, false, 12], [4, false, 8], [3, false, 5], [3, true, 3], [2, true, 2]].map(([digits, bare, letters]) => ({ digits, bare, letters }));
  function fit(values, width, most, shape) {
    let found;
    for (const style of styles) {
      const names = values.map(value => caption(value, { ...style, shape }));
      const size = Math.min(most, width / Math.max(1, ...names.map(measure)));
      if (!found || size > found.size) found = { names, size };
      if (size >= 0.8 * most) break;
    }
    return found;
  }

  function on(p) {
    const { draw } = p;
    function picture(image, x, y, width, height, { align = "middle", opacity = 1, backed } = {}) {
      const [, top, w, h] = gp.fit(image.texture, { x, y, width, height }).box, left = x + (width - w) * { start: 0, middle: 0.5, end: 1 }[align];
      if (backed && image.texture.format.startsWith("rgba") && media().view(image)) draw.checks(left + 1, top + 1, w - 2, h - 2, Math.max(3, Math.min(8, h / 4)), opacity);
      draw.image(image, left, top, w, h, { opacity });
    }

    function swatch(color, x, y, width, height, { opacity = 1, shadow } = {}) {
      const alpha = Math.max(0, Math.min(1, color[3] ?? 1));
      if (shadow) draw.rect(x, y, width, height, { radius: 3, fill: gp.fade(card, opacity), shadow });
      if (alpha < 1 && opacity === 1) draw.checks(x + 0.5, y + 0.5, width - 1, height - 1, 6);
      draw.rect(x, y, width, height, { radius: 3, fill: gp.fade(instruments.colorHex(color), alpha * opacity) });
      draw.rect(x + 0.5, y + 0.5, width - 1, height - 1, { radius: 2.5, stroke: gp.fade("#ffffff", 0.45 * opacity), strokeWidth: 1 });
    }

    function wave(of, x, y, width, height, color, weight = 1.6) {
      const note = width > 60 && height > 12 ? 14 : 0;
      if (note) p.text("♪", x, y + 5, color, 14, "start");
      x += note;
      width -= note;
      const count = Math.max(5, Math.round(width / (2.2 * weight))), pitch = width / count;
      const tall = i => Math.max(0.04, ...[0, 0.25, 0.5, 0.75, 1].map(k => Math.min(1, Math.abs(of((i + k) / count))))) * height / 2;
      p.path(Array.from({ length: count }, (_, i) => `M${(x + (i + 0.5) * pitch).toFixed(1)} ${(y - tall(i)).toFixed(1)}v${(2 * tall(i)).toFixed(1)}`).join(""),
        color, weight);
    }

    function value(value, { key, x, y, width, size = 18, height = 1.3 * size, color, digits, shape }) {
      const { dim, low, mint, red } = instruments, box = [x, y - height / 2, width, height];
      const ink = value == null ? color ? color + "80" : dim : broken(value) ? red : color ?? (value === false ? low : mint);
      if (Number.isFinite(value)) return p.number(value, { key, x, y, width, size, digits, color: ink });
      if (pictured(value)) return picture(value, ...box, { align: "end", backed: true });
      if (isColor(value, shape)) return swatch(value, ...box);
      if (heard(value)) return wave(ripple(value), x, y, width, height, ink);
      const room = isVector(value) ? (width + 6) / value.length - 6 : 0, places = Math.min(6, Math.floor(room / 6.5 - 0.35));
      if (places > 2 && value.every(n => Math.abs(n) < 10 ** (places - (n < 0))))
        return value.forEach((n, i) => p.number(n, { key: key && key + "," + i, x: x + i * (room + 6), y, width: room, size, digits: places, peers: value, color: ink }));
      const wide = isVector(value) ? numberWidth : measure, space = width - 1, least = Math.max(11, 0.5 * size), names = styles.map(style => caption(value, { ...style, whole: style.letters, letters: 48, shape }));
      if (value && typeof value === "object" && !isVector(value)) names.push(caption(value, { letters: 12, shape }));
      const name = names.find(name => least * wide(name) <= space) ?? names.at(-1), type = Math.max(9, Math.min(0.9 * size, space / wide(name)));
      draw.text(name, x + width, y + 0.364 * type, { color: ink, size: type, align: "end", maxWidth: width, digits: true });
    }
    return { picture, swatch, wave, value };
  }

  function tray(width, height, goods, kind, back, front) {
    const items = goods.map(item => ({ ...item, ...lead(item.value, kind) }));
    const written = new Map(), plain = items.filter(({ value, shape }) => value != null && !isColor(value, shape) && !pictured(value) && !heard(value));
    for (const group of Map.groupBy(plain, item => item.width).values()) {
      const { names, size } = fit(group.map(({ value }) => value), group[0].width - 6, 0.5 * group[0].height, kind);
      group.forEach((item, i) => written.set(item, [names[i], size]));
    }
    return instruments.face(width, height, p => {
      back(p);
      for (const item of items) {
        const { value, shape, x, y, width: w, height: h, opacity = 1, lift = 1 } = item, pale = color => gp.fade(color, opacity);
        const box = [x - w / 2, y - h / 2, w, h], shadow = { y: lift, blur: 1 + lift, color: gp.fade(shade, 0.55 * opacity) };
        if (value == null) {
          p.draw.rect(...box, { radius: 3, stroke: pale("#a3b1b5"), strokeWidth: 1.2 });
          p.text("—", x, y + 4, pale("#a3b1b5"), 12);
          continue;
        }
        if (isColor(value, shape)) {
          p.swatch(value, ...box, { opacity, shadow });
          continue;
        }
        p.draw.rect(...box, { radius: 3, fill: pale(card), shadow });
        if (pictured(value)) p.picture(value, x - w / 2 + 2, y - h / 2 + 2, w - 4, h - 4, { opacity, backed: true });
        else if (heard(value)) p.wave(ripple(value), x - w / 2 + 4, y, w - 8, 0.8 * h, pale(print), 1.2);
        else {
          const [name, size] = written.get(item);
          p.text(name, x, y + 0.36 * size, pale(print), size, "middle", w - 2);
        }
      }
      front?.(p);
    }).overflowHidden();
  }

  return { caption, legible, measure, chipWidth, ripple, tray, on };
}
