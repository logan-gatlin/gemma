interface Hand {
  readonly x: number;
  readonly y: number;
  readonly dx: number;
  readonly dy: number;
  readonly from: { readonly x: number; readonly y: number };
  moved(from: number, way: number, share: number | ((way: number) => number), limits?: { readonly min?: number; readonly max?: number; readonly stops?: number | readonly number[] }): number;
  settled(value: number, share: number, stops?: number | readonly number[]): number;
  taken(place: Vector2, reach: number): Vector2 | null;
}
interface Digits { readonly digits?: number; readonly whole?: number; readonly places?: number; readonly fixed?: number; readonly held?: string; readonly unit?: string }
interface Printed { readonly text: string; readonly edit: string; readonly unit: string }
const exponent = (value: number, places: number) => value.toExponential(places).replace(/\.?0*e\+?/, "e");

function decimal(value: number, { digits = 6, whole = 15, places = 3, fixed }: Digits = {}) {
  const held = fixed !== undefined;
  if (!Number.isInteger(places) || places < 0 || places > 100) throw RangeError("Invalid decimal precision");
  if (held || !places || !value || Math.abs(value) >= 10 ** -places) for (let n = held ? fixed : places; n >= 0; n--) {
    const text = value.toFixed(n), rounded = Number(text);
    if (text.includes("e") || text.replace(".", "").length > (n ? digits : Math.max(digits, whole)) || !rounded && value && places && !held) continue;
    return held ? rounded ? text : (0).toFixed(n) : String(rounded || 0);
  }
  return exponent(value, Math.max(0, Math.min(places, digits - 5)));
}

const rounded = (value: number, places: number) => Number(value.toFixed(Math.max(0, Math.min(100, places))));
function decimals(value: number) {
  const [digits, power = 0] = String(value).split("e");
  return Math.max(0, (digits.split(".")[1] ?? "").length - Number(power));
}
const sum = (a: number, b: number) => rounded(a + b, Math.max(decimals(a), decimals(b)));
const scrubbed = (initial: number, pixels: number, step: number) => sum(initial, rounded(pixels * step, decimals(pixels) + decimals(step)));
function placed(at: number, { min = 0, max = 1, step }: Measure, fine = 1) {
  const by = Number(((step ?? (max - min) / 1000) * fine).toPrecision(12));
  return sum(min, rounded(Math.round((max - min) * at / by) * by, decimals(by)));
}

const grain = (unit: number) => Number((1 / gp.roundUp(1 / unit)).toPrecision(1));
interface Drawn extends Measure { readonly whole: boolean; readonly span: number; readonly fine: number }
function drawn(initial: number, pixels: number, { step, unit, whole, span, fine }: Drawn, least: Profile["least"]) {
  if (!pixels) return initial;
  const base = span ? step ?? 0 : step ?? least(initial);
  const size = span ? 1.5 * span : Math.abs(initial) / 100, coarse = size > base ? Math.max(base, grain(size)) : base;
  const rate = span || coarse / (whole ? 4 : 2), pixel = fine * rate, straight = initial + pixels * pixel;
  const even = span || unit === "°" ? Infinity : Math.max(200 * rate, Math.abs(initial)), beyond = Math.abs(straight) - even;
  const value = beyond > 0 ? Math.sign(straight) * even * Math.exp(beyond / even) : straight, stop = 45 * Math.round(value / 45);
  const wide = beyond > 0 ? Math.max(coarse, grain(Math.abs(value) / 200)) : coarse, by = fine < 1 ? grain(wide * fine) : wide;
  if (unit === "°" && stop !== initial && Math.abs(stop - value) < 3 * pixel) return stop;
  return rounded(Math.round(value / by) * by, decimals(by));
}
function hand({ fine = 1, zoom = 1, from, dx, dy }: Pick<Hand, "from" | "dx" | "dy"> & { readonly fine?: number; readonly zoom?: number }): Pick<Hand, "settled" | "moved" | "taken"> {
  const pixel = fine / zoom;
  const settled: Hand["settled"] = (value, unit, stops = []) => {
    const least = unit * pixel, near = typeof stops === "number" ? [stops * Math.round(value / stops) || 0] : stops;
    const stop = near.find(stop => Math.abs(stop - value) < 3 * least);
    if (stop !== undefined && fine === 1) return stop;
    if (!least) return Number(value.toPrecision(12));
    const step = grain(1.5 * least);
    return rounded(Math.round(value / step) * step, decimals(step));
  };
  const moved: Hand["moved"] = (from, way, by, { stops, min = -Infinity, max = Infinity } = {}) => {
    if (!way) return from;
    const at = typeof by === "function" ? by : (way: number) => from + way * by, value = at(way);
    const unit = Math.max(Math.abs(at(way + 1) - value), Math.abs(value - at(way - 1)));
    return Math.max(min, Math.min(max, settled(value, unit, stops)));
  };
  const taken: Hand["taken"] = ([x, y], reach) => Math.hypot(from.x - x, from.y - y) > reach ? [from.x + dx, from.y + dy] : dx || dy ? [x + dx, y + dy] : null;
  return { settled, moved, taken };
}

function parseScalar(text: string) {
  if (!/^[+-]?(?:\d+\.?\d*|\.\d+)(?:e[+-]?\d+)?$/i.test(text.trim())) return NaN;
  return Number(text);
}

const plain = (value: number) => String(value).length > 16 && !Number.isInteger(value) ? Number(value.toPrecision(9)) : value;
numberProfiles.default = {
  format: (value, options) => ({
    text: decimal(plain(value), options), edit: String(value),
  }),
  parse: parseScalar,
  least: value => value ? grain(Math.max(0.01, Math.min(0.1, Math.abs(value) / 10))) : 0.1,
};
function shiftDecimal(token: string, amount: number) {
  const [base, power = 0] = token.split(/e/i);
  return base + "e" + (Number(power) + amount);
}
function shiftedEdit(value: number, amount: number) {
  const shifted = shiftDecimal(String(value), amount), scaled = Number(shifted);
  return Number.isFinite(scaled) && Number(shiftDecimal(String(scaled), -amount)) === value ? String(scaled) : shifted;
}

numberProfiles.percentage = {
  format(value, options = {}) {
    const shown = plain(value), scaled = Number(shiftDecimal(String(shown), 2));
    const text = !Number.isFinite(scaled) ? shiftDecimal(exponent(shown, 2), 2)
      : decimal(options.places === undefined ? Number(scaled.toFixed(1)) : scaled, { ...options, places: options.places ?? 1 });
    return { text, edit: shiftedEdit(value, 2), unit: "%" };
  },
  parse(text) {
    const token = text.trim().replace(/%$/, "").trim();
    return Number.isNaN(parseScalar(token)) ? NaN : Number(shiftDecimal(token, -2));
  },
  least: () => 0.01,
};

const durationUnits: readonly (readonly [string, number])[] = [["d", 86400000], ["h", 3600000], ["min", 60000], ["s", 1000], ["ms", 1]];
function parseTime(text: string, defaultScale: number) {
  const match = /^([+-]?(?:\d+\.?\d*|\.\d+)(?:e[+-]?\d+)?)\s*([a-z]+)?$/i.exec(text.trim());
  if (!match) return NaN;
  const suffix = match[2]?.toLowerCase(), unit = suffix === "m" ? "min" : suffix;
  const scale = unit ? durationUnits.find(([name]) => name === unit)?.[1] ?? NaN : defaultScale;
  return scale === 1 ? Number(shiftDecimal(match[1], -3)) : Number(match[1]) * (scale / 1000);
}
const inMs = (seconds: number) => {
  const whole = Math.round(seconds * 1000);
  return Math.abs(whole / 1000 - seconds) <= 1e-12 * Math.abs(seconds) ? whole : seconds * 1000;
};

function clockText(seconds: number, places = 0) {
  const unit = 10 ** places, size = Math.round(Math.abs(seconds) * unit);
  const hours = Math.floor(size / unit / 3600), minutes = Math.floor(size / unit / 60) % 60;
  const rest = (size % (60 * unit) / unit).toFixed(places).padStart(places ? places + 3 : 2, "0");
  return (seconds < 0 ? "-" : "") + (hours ? [hours, String(minutes).padStart(2, "0"), rest] : [minutes, rest]).join(":");
}

const clock = (seconds: number) => Number.isFinite(seconds) ? clockText(Math.trunc(seconds + Math.sign(seconds) * 1e-6)) : "—";

const shortTime = (ms: number, held?: string): [string, number] => Math.abs(ms) < 1000 && held !== "s" ? ["ms", 1] : ["s", 1000];
numberProfiles.duration = {
  hint: "Enter a time, for example 1.5s or 1:30.",
  format(value, options = {}) {
    const { fixed, held, digits = 6 } = options, shown = plain(value), ms = inMs(shown), size = Math.abs(Math.round(ms)), [unit, scale] = shortTime(ms, held), n = ms / scale;
    if (size < 60000 || !Number.isSafeInteger(size))
      return { text: Number.isSafeInteger(ms) && !fixed ? String(n) : decimal(n, { ...options, digits: held && unit === "ms" ? Math.min(4, digits) : digits }), edit: unit === "ms" ? shiftedEdit(value, 3) : String(value), unit };
    const text = clockText(shown, decimals(size / 1000));
    return { text: fixed ? clockText(shown, fixed) : text, edit: Math.abs(value) === size / 1000 ? text : value + "s" };
  },
  parse(text, current) {
    const token = text.trim();
    if (!token.includes(":")) return parseTime(token, shortTime(inMs(current ?? NaN))[1]);
    const parts = /^([+-]?)(?:(\d+):)?(\d+):([0-5]?\d)(\.\d*)?$/.exec(token);
    if (!parts || parts[2] && Number(parts[3]) >= 60) return NaN;
    const seconds = Number(parts[2] ?? 0) * 3600 + Number(parts[3]) * 60 + Number(parts[4]);
    return Number(parts[1] + seconds + (parts[5] ?? ""));
  },
  least: value => value ? 0.001 : 0.01,
};

const isNumber = (value: unknown): value is number => Number.isFinite(value);
function formatNumber(profile = "default", value: number | null, options: Digits = {}): Printed {
  if (!isNumber(value)) return { text: "—", edit: "", unit: "" };
  const rules = numberProfiles[profile];
  if (!rules) throw TypeError("Unknown number format " + profile);
  const { text, edit = text, unit = options.unit ?? "" } = rules.format(value, options);
  if ([text, edit, unit].some(token => typeof token !== "string"))
    throw TypeError("Expected text, edit and unit strings");
  return { text, edit, unit };
}
const written = (value: number) => String(Number.isInteger(value) ? value : Number(value.toPrecision(15)));
function numberText(value: number | null, { format, ...options }: Digits & Pick<Limits, "format"> = {}) {
  const free = isNumber(value) && [format, options.digits, options.places].every(limit => limit === undefined);
  const { text, unit } = free ? { text: written(value), unit: options.unit } : formatNumber(format, value, options);
  return unit ? text + " " + unit : text;
}
const unitShare = 0.73, unitGap = 3;
const cellWidth = (ch: string) => ".,: ".includes(ch) ? 0.269 : ch === "e" ? 0.583 : 0.648;
function numberWidth(text: string) {
  let width = 0;
  for (const ch of text) width += cellWidth(ch);
  return width;
}
function fitNumber(text: string, unit: string, size: number, room: number) {
  const most = unit ? (room - unitGap) / (numberWidth(text) + unitShare * instruments.measure(unit)) : room / numberWidth(text);
  return most < size ? Math.max(1, Math.floor(2 * most) / 2) : size;
}

function ownName(frame: Motion, key: string) {
  const asked = frame.asked ??= new Map(), times = asked.get(key) ?? 0;
  asked.set(key, times + 1);
  return times + ":" + key;
}

function stays(key: string, value: number, low: number, high: number, lull = 4000) {
  const frame = current().motion;
  if (!frame) return value >= high;
  const tracks = frame.tracks ??= new Map(), name = ownName(frame, "stays:" + key), old = tracks.get(name) as Stay | undefined;
  const until = value < low ? old?.until ?? frame.now + lull : undefined, over = value >= high || !!old?.over && (until === undefined || frame.now < until);
  tracks.set(name, { over, until });
  if (over && until !== undefined) frame.until = Math.min(frame.until ?? Infinity, until);
  return over;
}

const lull = 500, placesOf = (text: string) => text.includes("e") ? 0 : (text.split(".")[1] ?? "").length;
interface Fitting { readonly format?: string; readonly size?: number; readonly room?: number; readonly least?: number; readonly peers?: Numbers }
function numberSlot(key: string) {
  const frame = current().motion;
  return frame ? ownName(frame, "number:" + key) : key;
}
function steady(key: string, value: number | null, { format = "default", size = 16, room = Infinity, least = Math.min(size, 11), digits, peers = [], ...options }: Digits & Fitting = {}): Printed & { readonly size: number } {
  const tail = formatNumber(format, value, options).unit;
  const fits = (type: number) => Math.min(15, Math.floor((room - (tail ? unitGap + type * unitShare * instruments.measure(tail) : 0)) / (0.648 * type) - 0.5));
  const rules = { ...options, digits: digits ?? Math.max(4, fits(least)), whole: Math.max(5, fits(Math.min(least, 8))) };
  const frame = current().motion, tracks = frame && !frame.still ? frame.tracks ??= new Map() : undefined;
  const track = tracks?.get(key) as Steady | undefined, old = frame && track && frame.now < track.until ? track : null;
  const print = (value: number | null, fixed?: number) => {
    const { text, edit, unit } = formatNumber(format, value, { ...rules, fixed, held: old?.unit });
    return { text, edit, unit, size: fitNumber(text, unit, size, room) };
  };
  const natural = print(value);
  for (const peer of peers) natural.size = Math.min(natural.size, print(peer).size);
  if (!frame || !tracks || !isNumber(value)) return natural;
  const need = placesOf(natural.text), same = old?.unit === natural.unit && !natural.text.includes("e") ? old : null, places = Math.max(need, same?.places ?? 0);
  const shown = places > need ? print(value, places) : { ...natural }, until = track?.value === value ? track.until : frame.now + lull;
  shown.size = Math.min(shown.size, natural.size, same?.size ?? size);
  if (places > need || shown.size < natural.size || natural.unit !== tail) frame.until = Math.min(frame.until ?? Infinity, until);
  tracks.set(key, { value, places, until, unit: natural.unit, size: shown.size });
  return shown;
}

const labelSize = 12, labelGap = 6, paneEdge = 10, leastValue = 60;
const labelWidth = (label: string) => labelSize * instruments.measure(label);
const labelRoom = (width: number) => Math.max(width / 2 - paneEdge, width - 2 * paneEdge - labelGap - leastValue);
const paneFor = (label: string) => Math.min(2 * (labelWidth(label) + paneEdge), labelWidth(label) + 2 * paneEdge + labelGap + leastValue);
function paintLabel(draw: Paper, x: number, baseline: number, label: string, { axes = instruments.axisGlow, quiet = instruments.low, space }: { readonly axes?: readonly string[]; readonly quiet?: string; readonly space?: number } = {}) {
  draw.text(label, x, baseline, { size: labelSize, color: axes["XYZ".indexOf(label)] ?? quiet, digits: true, ...(space && { maxWidth: space }) });
}

function paintNumber({ draw, width, height }: Pick<Tools, "draw" | "width" | "height">, value: number | null, options: Parameters<Tools["number"]>[1] = {}) {
  const { key = "painted", format = "default", x = 0, y = height / 2, width: whole = width, align = "end", size = 16, color = instruments.mint,
    label, unit, digits = 6, peers, clocks } = options;
  const tag = label ? labelWidth(label) + labelGap : 0, room = whole - tag;
  const own = isNumber(value) && clocks && clock(value);
  const print = own ? { text: own, unit: "", size: fitNumber(own, "", size, room) } : steady(numberSlot(key), value, { format, unit, digits, size, room, peers }), type = print.size;
  const small = unitShare * type, tail = print.unit ? unitGap + small * instruments.measure(print.unit) : 0;
  const wide = type * numberWidth(print.text) + tail, spare = { start: 0, middle: 0.5, end: 1 }[align] * (room - wide);
  const right = x + tag + spare + wide - tail, baseline = y + 0.364 * type;
  if (label) paintLabel(draw, x, baseline, label);
  draw.text(print.text, right, baseline, { size: type, color: Number.isFinite(value) ? color : instruments.dim, align: "end", digits: true });
  if (print.unit) draw.text(print.unit, right + unitGap, baseline, { size: small, color: options.color ?? instruments.low, digits: true });
}
