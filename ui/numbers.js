function exponent(value, places) {
  return value.toExponential(places).replace("e+", "e");
}

function decimal(value, { digits = 6, places = 3, compact = false } = {}) {
  if (!Number.isInteger(places) || places < 0 || places > 100) throw RangeError("Invalid decimal precision");
  if (value === 0) value = 0;
  const magnitude = Math.abs(value);
  if (places === 0 || magnitude === 0 || magnitude >= 10 ** -places) {
    for (let precision = places; precision >= 0; precision--) {
      const candidate = value.toFixed(precision);
      if (!candidate.includes("e") && candidate.replace(".", "").length <= digits)
        return compact ? String(Number(candidate)) : candidate;
    }
  }
  return exponent(value, Math.max(0, Math.min(places, digits - 5)));
}

function adaptiveRate(initial, floor) {
  const target = Math.abs(initial) / 200;
  if (target <= floor) return floor;
  const base = 10 ** Math.floor(Math.log10(target));
  const n = target / base;
  return Math.max(floor, base * (n < 1.5 ? 1 : n < 3.5 ? 2 : n < 7.5 ? 5 : 10));
}

const rounded = (value, places) => Number(value.toFixed(Math.max(0, Math.min(100, places))));
function decimals(value) {
  const [digits, power = 0] = String(value).split("e");
  return Math.max(0, (digits.split(".")[1] ?? "").length - power);
}
const sum = (a, b) => rounded(a + b, Math.max(decimals(a), decimals(b)));
const scrubbed = (initial, pixels, rate) => sum(initial, rounded(pixels * rate, Math.ceil(Math.log10(32 / rate))));
function placed(at, { min, max, step }) {
  const by = step ?? (max - min) / 1000;
  return sum(min, rounded(Math.round((max - min) * at / by) * by, decimals(by)));
}

function increment({ step, min, max, integer }) {
  return step ?? (integer ? 1 : min != null && max != null ? (max - min) / 100 : 0.1);
}

function parseScalar(text) {
  if (!/^[+-]?(?:\d+\.?\d*|\.\d+)(?:e[+-]?\d+)?$/i.test(text.trim())) return NaN;
  return Number(text);
}

numberProfiles.default = {
  format: (value, options) => ({
    text: options?.precise ? String(value) : decimal(value, options), edit: String(value),
  }),
  parse: parseScalar,
  step: (value, direction, options) => sum(value, direction * increment(options)),
  scrub(initial, pixels, options) {
    const rate = increment(options) / (options.integer ? 8 : 4);
    const calibrated = options.step != null || (options.min != null && options.max != null);
    return scrubbed(initial, pixels, calibrated ? rate : adaptiveRate(initial, rate));
  },
};
numberProfiles.integer = {
  ...numberProfiles.default,
  format(value, { digits = 10, precise } = {}) {
    if (!Number.isInteger(value)) return numberProfiles.default.format(value, { digits, precise });
    const raw = String(value);
    const fits = !raw.includes("e") && raw.length <= digits;
    const text = precise || fits ? raw : exponent(value, Math.max(0, Math.min(6, digits - 5)));
    return { text, edit: raw };
  },
};
numberProfiles.scientific = {
  ...numberProfiles.default,
  format: (value, { places = 3 } = {}) => ({ text: exponent(value, places), edit: String(value) }),
};
function shiftDecimal(token, amount) {
  const [base, power = 0] = token.split(/e/i);
  return base + "e" + (Number(power) + amount);
}

numberProfiles.percentage = {
  format(value, options = {}) {
    const shifted = shiftDecimal(String(value), 2);
    const scaled = Number(shifted);
    const edit = Number.isFinite(scaled) && Number(shiftDecimal(String(scaled), -2)) === value
      ? String(scaled) : shifted;
    const text = Number.isFinite(scaled) ? decimal(scaled, { places: 1, ...options })
      : shiftDecimal(exponent(value, 2), 2);
    return { text, edit, unit: "%" };
  },
  parse(text) {
    const token = text.trim().replace(/%$/, "").trim();
    return Number.isNaN(parseScalar(token)) ? NaN : Number(shiftDecimal(token, -2));
  },
  step: (value, direction) => sum(value, direction / 100),
  scrub: (initial, pixels, { min, max }) =>
    scrubbed(initial, pixels, min != null && max != null ? 1 / 400 : adaptiveRate(initial / 2, 1 / 400)),
};

const durationUnits = [["d", 86400000], ["h", 3600000], ["min", 60000], ["s", 1000], ["ms", 1]];
function parseTime(text, defaultScale) {
  const match = /^([+-]?(?:\d+\.?\d*|\.\d+)(?:e[+-]?\d+)?)\s*([a-z]+)?$/i.exec(text.trim());
  if (!match) return NaN;
  const suffix = match[2]?.toLowerCase(), unit = suffix === "m" ? "min" : suffix;
  return inSeconds(Number(match[1]), unit ? durationUnits.find(([name]) => name === unit)?.[1] : defaultScale);
}
const inSeconds = (value, scale) => scale < 1000 ? value * scale / 1000 : value * (scale / 1000);
const inMs = seconds => {
  const whole = Math.round(seconds * 1000);
  return Math.abs(whole / 1000 - seconds) <= 1e-12 * Math.abs(seconds) ? whole : seconds * 1000;
};

numberProfiles.clock = {
  ...numberProfiles.default,
  hint: "Enter a time, for example 1.5s or 1:30.",
  scrub(initial, pixels, options) {
    if (pixels === 0) return initial;
    const seconds = numberProfiles.default.scrub(initial, pixels, options);
    const ms = Math.round(Math.abs(seconds) * 1000);
    return ms >= 360000000 ? seconds : Math.sign(seconds) * ms / 1000;
  },
  format(value) {
    const ms = Math.round(Math.abs(value) * 1000);
    if (ms >= 360000000 || (value !== 0 && Math.abs(value) < 0.001))
      return { text: decimal(value, { digits: 11, places: 6, compact: true }), edit: String(value), unit: "s" };
    const pair = n => String(Math.floor(n)).padStart(2, "0");
    const sign = value < 0 ? "-" : "";
    const time = [ms / 3600000, ms / 60000 % 60, ms / 1000 % 60].map(pair).join(":");
    const text = sign + time + "." + String(ms % 1000).padStart(3, "0");
    return { text, edit: ms / 1000 === Math.abs(value) ? text : String(value) };
  },
  parse(text) {
    const token = text.trim();
    if (!token.includes(":")) return parseTime(token, 1000);
    const parts = /^([+-]?)(?:(\d+):)?(\d+):([0-5]?\d)(\.\d+)?$/.exec(token);
    if (!parts || (parts[2] && Number(parts[3]) >= 60)) return NaN;
    const seconds = Number(parts[2] ?? 0) * 3600 + Number(parts[3]) * 60 + Number(parts[4]);
    return Number(parts[1] + seconds + (parts[5] ?? ""));
  },
};

numberProfiles.duration = (() => {
  const rungs = [0, 1, 10, 100, 1e3, 1e4, 6e4, 6e5, 36e5, 36e6, 864e5, 864e6];
  const unitFor = ms => durationUnits.find(([, scale]) => Math.abs(ms) >= scale) ?? durationUnits.at(-1);
  return {
    hint: "Enter a time, for example 250ms or 1.5s.",
    format(value, options = {}) {
      const ms = inMs(value), [unit, scale] = unitFor(ms);
      const edit = n => inSeconds(n, scale) === value ? String(n) : value + "s";
      if (Number.isSafeInteger(ms)) for (let places = 0; places <= 8; places++) {
        const n = Number((ms / scale).toFixed(places));
        if (Math.round(n * scale) === ms) return { text: String(n), edit: edit(n), unit };
      }
      return { text: decimal(ms / scale, options), edit: edit(ms / scale), unit };
    },
    parse(text, current) {
      return parseTime(text, unitFor(inMs(current))[1]);
    },
    step(value, direction) {
      const ms = inMs(value), size = Math.abs(ms), away = ms * direction >= 0;
      const at = rungs.findLastIndex(rung => away ? rung <= size : rung < size), by = Math.max(1, rungs[at] / 10);
      const next = away ? Math.min(sum(size, by), rungs[at + 1] ?? Infinity) : Math.max(sum(size, -by), rungs[at]);
      return inSeconds(next * (Math.sign(ms) || direction), 1);
    },
    scrub(initial, pixels) {
      const from = inMs(initial), scale = unitFor(from)[1];
      return inSeconds(scrubbed(from, pixels, scale * adaptiveRate(from / scale, scale === 1 ? 1 / 8 : 0.005)), 1);
    },
  };
})();

function formatNumber(profile = "default", value, options = {}) {
  if (!Number.isFinite(value)) return { text: "—", edit: "", unit: "" };
  const rules = numberProfiles[profile];
  if (!rules) throw TypeError("Unknown number format " + profile);
  const { text, edit = text, unit = options.unit ?? "" } = rules.format(value, options);
  if ([text, edit, unit].some(token => typeof token !== "string"))
    throw TypeError("Expected text, edit and unit strings");
  return { text, edit, unit };
}

function formatField(profile, value, options, live = false) {
  return formatNumber(profile, value, {
    ...options, compact: !live, places: live ? 3 : 4, digits: options.precise ? 16 : 8,
  });
}

function numberCells(text) {
  return text.length - (text.includes(".") ? 0.5 : 0);
}

function inlineNumberEntry(draft, capture) {
  const { text, selected } = draft;
  const [anchor, head] = draft.selection ?? [selected ? 0 : text.length, text.length];
  return {
    ...draft,
    window(limit, dots = true) {
      let offset = 0;
      const glyphs = Array.from(text, ch => {
        const index = offset;
        offset += ch.length;
        return { ch, index };
      });
      if (glyphs.length <= limit) return { glyphs, end: text.length };
      const cursor = glyphs.findIndex(glyph => glyph.index >= head);
      const start = cursor < 0 ? glyphs.length - limit
        : Math.max(0, Math.min(glyphs.length - limit, cursor - Math.floor(limit * 0.7)));
      const run = glyphs.slice(start, start + limit), end = glyphs[start + limit]?.index ?? text.length;
      if (dots && start) run[0] = { ch: "…", index: 0 };
      if (dots && end < text.length) run[limit - 1].ch = "…";
      return { glyphs: run, end: dots ? text.length : end };
    },
    mark(stops) {
      capture(stops);
      const x = index => (stops.find(([offset]) => offset >= index) ?? stops.at(-1))[1];
      return [x(Math.min(anchor, head)), x(Math.max(anchor, head))];
    },
  };
}

function paintNumber(p, value, options = {}) {
  const { format = "default", x = 0, y = p.height / 2, width = p.width,
    align = "end", size = 16, color = instruments.mint, unitColor = instruments.low,
    stacked = false, digits = format === "integer" ? 10 : 6 } = options;
  const result = formatNumber(format, value, { ...options, digits });
  const unit = result.unit;
  const suffixSize = Math.min(14, size * 0.7);
  const space = Math.max(1, width - (unit ? 6 + unit.length * suffixSize * 0.65 : 0));
  const right = x + space;
  const middle = align === "center" || align === "middle";
  const { entry } = options;
  const run = entry?.window(options.entryDigits ?? Math.max(5, Math.floor(space / 5.5)));
  const token = run ? run.glyphs.map(g => g.ch).join("") : options.token;
  const parts = token != null ? [token] : stacked ? result.text.split("e") : [result.text];
  const text = parts[0];
  const cells = run ? run.glyphs.reduce((sum, { ch }) => sum + (ch === "." ? 0.5 : 1), 0) : numberCells(text);
  const scientific = !stacked && text.includes("e");
  const reserve = options.slots ?? (scientific ? text.split("e")[0].replace("-", "").length + 5.5
    : format === "default" ? digits + 0.5 : 0);
  const pitch = Math.min(size / 1.68, space / Math.max(cells, reserve, 1));
  const font = pitch * 1.68;
  const baseline = y + font * 0.35 - (parts.length > 1 ? 7 : 0);
  if (!Number.isFinite(value) && !entry) {
    p.text(middle ? x + space / 2 : right, baseline, text, instruments.dim, font,
      middle ? "middle" : "end", space);
    return;
  }
  let edge = middle ? x + (space + cells * pitch) / 2 : right;
  const stops = run && [[run.end, edge]];
  for (let i = (run ? run.glyphs.length : text.length) - 1; i >= 0; --i) {
    const ch = run ? run.glyphs[i].ch : text[i];
    const cell = ch === "." ? pitch / 2 : pitch;
    p.text(edge - cell / 2, baseline, ch, color, font);
    edge -= cell;
    if (run) stops.push([run.glyphs[i].index, edge]);
  }
  if (run) {
    const [left, right] = entry.mark(stops.reverse());
    const bottom = options.markY ?? Math.min(p.height - 3, y + size * 0.6);
    if (left === right) p.line(left, y - font * 0.52, left, bottom, color, 1.3);
    else p.line(left, bottom, right, bottom, color, 1.5);
  }
  if (parts.length > 1) p.text(x + space / 2, y + 16, "e" + parts[1], color, 13);
  if (unit) p.text(right + 6, baseline, unit, unitColor, suffixSize, "start");
  return edge;
}

function numericReadout(value, options = {}) {
  const { width = 212, height = 44, inset = 10, size = 23 } = options;
  return instruments.screen(height, p => p.number(value, {
    ...options, size, x: inset, width: width - inset * 2,
  }), width);
}
