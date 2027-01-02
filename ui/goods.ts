function screenOf(value: unknown) {
  if (!value || typeof value !== "object") return;
  const medium = media().mediaIn(value, false);
  if (medium) return medium === "points" ? undefined : medium;
  if ("width" in value && "height" in value && "data" in value && (typeof value.data === "function" || ArrayBuffer.isView(value.data))) return "texture";
  if ("layers" in value && Array.isArray(value.layers) && value.layers.every(isLayer) && (value.layers.some(Boolean) || Object.keys(value).length === 1)) return "drawing";
}
function isLayer(layer: unknown) {
  if (layer == null) return true;
  const path = typeof layer === "object" && "path" in layer && layer.path;
  return Array.isArray(path) ? path.every((part: { readonly path?: unknown } | null) => part == null || isPath(part.path)) : isPath(path);
}
function isPath(path: unknown) {
  return !!path && typeof path === "object" && "contours" in path && Array.isArray(path.contours);
}

function goods() {
  const card = "#fbfaf4";
  interface Manner { readonly digits?: number; readonly bare?: boolean; readonly letters?: number; readonly whole?: number; readonly shape?: Kind }
  const drawn = (value: unknown): value is Picture => screenOf(value) === "texture";
  const broken = (value: unknown) => drawn(value) && media().mediaError(value) !== null;
  const pictured = (value: unknown): value is Picture => drawn(value) && !broken(value);
  const isVector = (value: unknown): value is Numbers => Array.isArray(value) && value.length > 1 && value.length < 5 && value.every(Number.isFinite);
  const widths: readonly (readonly [RegExp, number])[] = [[/[ .,:;!'`ijlJ()[\]-]/, 0.34], [/[frtI{}/\\_?"°]/, 0.48], [/[\d+=<>$~^]/, 0.58], [/[mwMW@%]|[^\0-\u10ff]/, 0.98], [/[A-Z&]/, 0.76]];
  const spans = new Map<string, number>(), span = (c: string) => widths.find(([kind]) => kind.test(c))?.[1] ?? 0.64;
  function measure(text: string) {
    let sum = 0;
    for (const c of String(text)) {
      let wide = spans.get(c);
      if (wide === undefined) spans.set(c, wide = span(c));
      sum += wide;
    }
    return sum;
  }

  function figure(n: number, digits: number, bare: boolean, whole: number) {
    const size = Math.abs(n), long = size >= 1e15 || String(Math.floor(size)).length > Math.max(5, whole);
    if (size && (long || size < 1e-3)) return exponent(n, digits - 1);
    const text = String(Number(n.toPrecision(Math.max(digits, String(Math.floor(size)).length))));
    return bare ? text.replace(/^(-?)0\./, "$1.") : text;
  }

  function thing(value: object, shape?: Kind) {
    const medium = media().mediaIn(value, false), holds = ({ fields }: Kind) => fields && Object.keys(fields).every(key => fields[key].optional || Object.hasOwn(value, key));
    const name = drawn(value) ? "image" : heard(value) ? "sound" : medium ?? members(shape).find(holds)?.name ?? "value";
    return name[0].toUpperCase() + name.slice(1);
  }

  const textIn = (record: object) => Object.values(record).find((value): value is string => typeof value === "string" && value.trim() !== "");
  function gist(record: object, style: Manner) {
    const text = textIn(record);
    if (text) return caption(text, style);
    const [key, value] = Object.entries(record).find(([, value]) => value != null && typeof value !== "object") ?? [];
    return key && caption(key, { letters: 8 }) + " " + caption(value, style);
  }
  const signs: Table<string> = { "\n": "↵", "\t": "⇥", " ": "␣" };
  const legible = (text: string) => (text.length > 600 ? text.slice(0, 300) + text.slice(-300) : text).replaceAll(/\r\n?/g, "\n").replaceAll(/[\n\t]|^ +| +$/g, blanks => signs[blanks[0]].repeat(blanks.length))
    .replaceAll(/[\u0000-\u001f\ufffe\uffff]/gu, "�").toWellFormed();

  function caption(value: unknown, { digits = 3, bare = false, letters = 5, whole = letters, shape }: Manner = {}): string {
    if (value == null) return "—";
    if (value instanceof Date) return Number.isNaN(value.getTime()) ? "Invalid date" : value.toISOString().replace(".000Z", "Z");
    if (value instanceof Map || value instanceof Set) return value.constructor.name + " · " + media().plural(value.size, "item");
    if (ArrayBuffer.isView(value) && !(value instanceof DataView)) return value.constructor.name + " · " + media().plural((value as Uint8Array).length, "item");
    if (typeof value === "boolean") return value ? "True" : "False";
    if (typeof value === "number") return figure(value, digits, bare, whole);
    if (typeof value === "string") {
      const chars = Array.from(legible(value));
      return chars.slice(0, letters).join("") + (chars.length > letters ? "…" : "") || "“”";
    }
    const roomy = letters > 24, part = (value: unknown) => caption(value, { digits, bare, whole, letters: 12 });
    if (!Array.isArray(value)) {
      const name = broken(value) ? "Failed" : thing(value, shape);
      if (name !== "Value") return name;
      return (roomy ? Object.entries(value).slice(0, 12).map(([key, value]) => key + " " + part(value)).join(", ") : gist(value, { digits, bare, whole, letters })) || name;
    }
    const told: boolean = roomy && value.length && value.length < 13 && value.every(item => item === null || typeof item !== "object") || isVector(value);
    return told ? value.map(part).join(", ") : media().plural(value.length, members(shape).find(({ items }) => items)?.items?.name ?? "item");
  }

  const heard = (value: unknown): value is Sound => screenOf(value) === "sound";

  const styles = ([[6, false, 12], [4, false, 8], [3, false, 5], [3, true, 3], [2, true, 2]] as const).map(([digits, bare, letters]) => ({ digits, bare, letters }));
  function on(p: Pick<Tools, "draw" | "text" | "path" | "number">): Pick<Tools, "picture" | "swatch" | "wave" | "value"> {
    const { draw } = p;
    const picture: Tools["picture"] = (image, x, y, width, height, { align = "middle", opacity = 1, backed } = {}) => {
      const [, top, w, h] = gp.fit(image, { x, y, width, height }).box, left = x + (width - w) * { start: 0, middle: 0.5, end: 1 }[align];
      if (backed && media().about(media().forDisplay(image)).texture.format.startsWith("rgba")) draw.checks(left + 1, top + 1, w - 2, h - 2, Math.max(3, Math.min(8, h / 4)), opacity);
      draw.image(image, left, top, w, h, { opacity });
    };

    const swatch: Tools["swatch"] = (color, x, y, width, height, { opacity = 1, shadow } = {}) => {
      const alpha = Math.max(0, Math.min(1, color[3]));
      if (shadow) draw.rect(x, y, width, height, { radius: 3, fill: gp.fade(card, opacity), shadow });
      if (alpha < 1 && opacity === 1) draw.checks(x + 0.5, y + 0.5, width - 1, height - 1, 6);
      draw.rect(x, y, width, height, { radius: 3, fill: gp.fade(gp.hex(color.slice(0, 3)), alpha * opacity) });
      draw.rect(x + 0.5, y + 0.5, width - 1, height - 1, { radius: 2.5, stroke: gp.fade("#ffffff", 0.45 * opacity), strokeWidth: 1 });
    };

    const wave: Tools["wave"] = ({ samples }, x, y, width, height, color, fault = instruments.red, line = false) => {
      if (width < 4 || height < 4) return;
      const weight = 1.6, note = !line && width > 60 && height > 12 ? 14 : 0;
      if (note) p.text("♪", x, y + 5, color, 14, "start");
      x += note;
      width -= note;
      if (line) p.path(`M${x} ${y}h${width}`, color, weight);
      if (!samples.length) {
        if (line) return;
        const dash = Math.min(10, width / 2);
        return p.path(`M${x + (width - dash) / 2} ${y}h${dash}`, color, weight);
      }
      const count = Math.round(width / (2.2 * weight)), pitch = width / count, frames = samples.length / 2;
      const reach = (height - weight) / 2 - Math.min(4, height / 8);
      let bars = "", tips = "";
      for (let i = 0; i < count; i++) {
        const first = Math.floor(i * frames / count), end = Math.max(first + 1, Math.floor((i + 1) * frames / count));
        let peak = 0;
        for (let j = first * 2; j < end * 2; j++) {
          const level = Math.abs(samples[j]);
          if (level > peak) peak = level;
        }
        const at = (x + (i + 0.5) * pitch).toFixed(1), tall = Math.max(0.1, Math.min(1, peak) * reach);
        const top = (y - tall).toFixed(1), bottom = (y + tall).toFixed(1);
        bars += `M${at} ${top}V${bottom}`;
        if (peak > 1) tips += `M${at} ${top}v1M${at} ${bottom}v-1`;
      }
      p.path(bars, color, weight);
      if (tips) p.path(tips, fault, weight);
    };

    const value: Tools["value"] = (value, { key, x, y, width, size = 18, height = 1.3 * size, color, digits, shape }) => {
      const { dim, low, mint, red } = instruments, box: Vector4 = [x, y - height / 2, width, height];
      const ink = value == null ? color ? color + "80" : dim : broken(value) ? red : color ?? (value === false ? low : mint);
      if (isNumber(value)) return p.number(value, { key, x, y, width, size, digits, color: ink });
      if (pictured(value)) return picture(value, ...box, { align: "end", backed: true });
      if (shape && isColored(value, shape)) return swatch(value, ...box);
      if (heard(value)) return wave(value, x, y, width, height, ink);
      const room = isVector(value) ? (width + 6) / value.length - 6 : 0, places = Math.min(6, Math.floor(room / 6.5 - 0.35));
      if (places > 2 && isVector(value) && value.every(n => Math.abs(n) < 10 ** (places - Number(n < 0))))
        return value.forEach((n, i) => p.number(n, { key: key && key + "," + i, x: x + i * (room + 6), y, width: room, size, digits: places, peers: value, color: ink }));
      const wide = isVector(value) ? numberWidth : measure, space = width - 1, least = Math.max(11, 0.5 * size), names = styles.map(style => caption(value, { ...style, whole: style.letters, letters: 48, shape }));
      if (value && typeof value === "object" && !isVector(value)) names.push(caption(value, { letters: 12, shape }));
      const name = names.find(name => least * wide(name) <= space) ?? names[names.length - 1], type = Math.max(9, Math.min(0.9 * size, space / wide(name)));
      draw.text(name, x + width, y + 0.364 * type, { color: ink, size: type, align: "end", maxWidth: width, digits: true });
    };
    return { picture, swatch, wave, value };
  }

  return { caption, legible, measure, on };
}
