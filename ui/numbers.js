function exponent(value, places, compact = false) {
  return value.toExponential(places).replace(compact ? /\.?0*e\+?/ : "e+", "e");
}

function decimal(value, { digits = 6, places = 3, compact = false } = {}) {
  if (!Number.isInteger(places) || places < 0 || places > 100) throw RangeError("Invalid decimal precision");
  if (value === 0) value = 0;
  const magnitude = Math.abs(value);
  if (places === 0 || magnitude === 0 || magnitude >= 10 ** -places) {
    for (let precision = places; precision >= 0; precision--) {
      const candidate = value.toFixed(precision);
      if (!candidate.includes("e") && candidate.replace(".", "").length <= digits && (Number(candidate) || !value || !places))
        return compact ? String(Number(candidate)) : candidate;
    }
  }
  return exponent(value, Math.max(0, Math.min(places, digits - 5)), compact);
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
    text: decimal(value, options), edit: String(value),
  }),
  parse: parseScalar,
  scrub(initial, pixels, options) {
    const rate = increment(options) / (options.integer ? 8 : 4);
    const calibrated = options.step != null || (options.min != null && options.max != null);
    return scrubbed(initial, pixels, calibrated ? rate : adaptiveRate(initial, rate));
  },
};
numberProfiles.integer = {
  ...numberProfiles.default,
  format(value, { digits = 10 } = {}) {
    if (!Number.isInteger(value)) return numberProfiles.default.format(value, { digits });
    const raw = String(value), fits = !raw.includes("e") && raw.length <= digits;
    return { text: fits ? raw : exponent(value, Math.max(0, Math.min(6, digits - 5))), edit: raw };
  },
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
    const { places = 1, compact } = options, text = !Number.isFinite(scaled) ? shiftDecimal(exponent(value, 2), 2)
      : decimal(compact ? scaled : Number(scaled.toFixed(places)), { places, ...options });
    return { text, edit, unit: "%" };
  },
  parse(text) {
    const token = text.trim().replace(/%$/, "").trim();
    return Number.isNaN(parseScalar(token)) ? NaN : Number(shiftDecimal(token, -2));
  },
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

const shortTime = ms => Math.abs(ms) < 1000 ? ["ms", 1] : ["s", 1000];
numberProfiles.duration = {
  hint: "Enter a time, for example 1.5s or 1:30.",
  format(value, options) {
    const ms = inMs(value), size = Math.abs(Math.round(ms)), [unit, scale] = shortTime(ms), n = ms / scale;
    if (size < 60000 || !Number.isSafeInteger(size))
      return { text: Number.isSafeInteger(ms) ? String(n) : decimal(n, options), edit: inSeconds(n, scale) === value ? String(n) : value + "s", unit };
    const [hours, minutes, seconds] = [size / 3600000, size / 60000 % 60, size / 1000 % 60].map(Math.floor), pair = n => String(n).padStart(2, "0");
    const text = (value < 0 ? "-" : "") + (hours ? hours + ":" + pair(minutes) : minutes) + ":" + pair(seconds) + String(size % 1000 / 1000).slice(1);
    return { text, edit: Math.abs(value) === size / 1000 ? text : value + "s" };
  },
  parse(text, current) {
    const token = text.trim();
    if (!token.includes(":")) return parseTime(token, shortTime(inMs(current))[1]);
    const parts = /^([+-]?)(?:(\d+):)?(\d+):([0-5]?\d)(\.\d*)?$/.exec(token);
    if (!parts || parts[2] && Number(parts[3]) >= 60) return NaN;
    const seconds = Number(parts[2] ?? 0) * 3600 + Number(parts[3]) * 60 + Number(parts[4]);
    return Number(parts[1] + seconds + (parts[5] ?? ""));
  },
  scrub(initial, pixels) {
    const share = 1000 / shortTime(inMs(initial))[1];
    return scrubbed(initial, pixels, adaptiveRate(initial * share, share > 1 ? 1 / 8 : 0.005) / share);
  },
};

function formatNumber(profile = "default", value, options = {}) {
  if (!Number.isFinite(value)) return { text: "—", edit: "", unit: "" };
  const rules = numberProfiles[profile];
  if (!rules) throw TypeError("Unknown number format " + profile);
  const { text, edit = text, unit = options.unit ?? "" } = rules.format(value, options);
  if ([text, edit, unit].some(token => typeof token !== "string"))
    throw TypeError("Expected text, edit and unit strings");
  return { text, edit, unit };
}

const unitShare = 0.73, unitGap = 3;
const cellWidth = ch => ".,: ".includes(ch) ? 0.269 : ch === "e" ? 0.583 : 0.648;
const numberWidth = text => Array.from(text).reduce((sum, ch) => sum + cellWidth(ch), 0);
function fitNumber(text, unit, size, room) {
  const most = unit ? (room - unitGap) / (numberWidth(text) + unitShare * instruments.measure(unit)) : room / numberWidth(text);
  return most < size ? Math.max(1, Math.floor(2 * most) / 2) : size;
}

const labelSize = 12, labelGap = 6;
function paintLabel(draw, x, baseline, label, { axes = instruments.axisGlow, quiet = instruments.low, space } = {}) {
  draw.text(x, baseline, label, { size: labelSize, color: axes["XYZ".indexOf(label)] ?? quiet, digits: true, ...(space && { maxWidth: space }) });
}

function paintNumber({ draw, width, height }, value, options = {}) {
  const { format = "default", x = 0, y = height / 2, width: whole = width, align = "end", size = 16, color = instruments.mint,
    label, unit, compact = false, digits = format === "integer" ? 10 : 6 } = options;
  const tag = label ? labelSize * instruments.measure(label) + labelGap : 0, room = whole - tag;
  const print = formatNumber(format, value, { unit, compact, digits }), type = fitNumber(print.text, print.unit, size, room);
  const small = unitShare * type, tail = print.unit ? unitGap + small * instruments.measure(print.unit) : 0;
  const wide = type * numberWidth(print.text) + tail, spare = { start: 0, middle: 0.5, end: 1 }[align] * (room - wide);
  const right = x + tag + spare + wide - tail, baseline = y + 0.364 * type;
  if (label) paintLabel(draw, x, baseline, label);
  draw.text(right, baseline, print.text, { size: type, color: Number.isFinite(value) ? color : instruments.dim, align: "end", digits: true });
  if (print.unit) draw.text(right + unitGap, baseline, print.unit, { size: small, color: options.color ?? instruments.low, digits: true });
}
