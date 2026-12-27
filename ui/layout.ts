const { fieldSize, spacing, corners } = host;

interface Measure { readonly profile?: string; readonly unit?: string; readonly from?: number; readonly min?: number; readonly max?: number; readonly step?: number; readonly words?: boolean; readonly rail?: Vector2 }
interface Surface extends Size { readonly root: Data }
interface Pane { readonly width?: number; readonly height?: number; readonly size?: number; readonly inset?: number; readonly label?: string }
interface Choice { readonly option: Literal; readonly print: string; readonly wrong?: boolean }
interface Group { readonly label?: string; readonly keys: readonly Choice[] }
interface Select extends Pane {
  readonly binding: string; readonly groups: readonly Group[]; readonly path?: string; readonly whole?: unknown;
  readonly tall?: number; readonly sets?: (option: Literal) => Sets;
}
function surface(width: number, height: number, box: Element): Surface {
  return { width, height, root: box.build(width, height) };
}

function given<T extends object>(options: T): T {
  const result: Style = {};
  for (const key of Object.keys(options)) {
    const value = (options as Style)[key];
    if (value === undefined) continue;
    if (key === "__proto__") Object.defineProperty(result, key, { value, writable: true, enumerable: true, configurable: true });
    else result[key] = value;
  }
  return result as T;
}
function named(key: string) {
  if (typeof key !== "string" || !key) throw TypeError("Expected a binding name");
  return key;
}
function writePath(path: Path) {
  if (!Array.isArray(path) || !path.length || !path.every(step => typeof step === "string" || Number.isInteger(step) && step >= 0))
    throw TypeError("Expected a path of keys and indexes");
  return path.map(step => "/" + String(step).replaceAll("~", "~0").replaceAll("/", "~1")).join("");
}
const readPath = (path?: string) => (path || "").split("/").slice(1).map(step => step.replaceAll("~1", "/").replaceAll("~0", "~"));
const valueAt = (value: unknown, path?: string) => readPath(path).reduce((part, step) =>
  part !== null && typeof part === "object" && Object.hasOwn(part, step) ? Reflect.get(part, step) : undefined, value);
function replaceAt(value: unknown, path: string, next: unknown) {
  const replace = (value: unknown, [step, ...rest]: readonly string[]): unknown => {
    if (step === undefined) return next;
    const copy = (Array.isArray(value) ? [...value, ...Array(Math.max(0, Number(step) - value.length)).fill(null)] : { ...value as object }) as Style;
    copy[step] = replace(copy[step], rest);
    return copy;
  };
  return replace(value, readPath(path));
}

interface Written { readonly text: string; readonly edit?: string; readonly unit?: string }
interface Profile {
  readonly hint?: string;
  readonly format: (value: number, options?: Digits) => Written;
  readonly parse: (text: string, current?: number) => number;
  readonly least: (value: number) => number;
}
const numberProfiles: Record<string, Profile> = Object.create(null);
function numberRules({ format = "default", unit, from, min, max, step, words }: Limits & { readonly words?: boolean }): Measure {
  if (typeof format !== "string" || !numberProfiles[format]) throw TypeError("Unknown number format " + format);
  const limits = [min, max, step].filter(n => n !== undefined);
  if (![from ?? 0, ...limits].every(Number.isFinite) || (min ?? -Infinity) > (max ?? Infinity) || (step ?? 1) <= 0)
    throw RangeError("Expected finite limits and a positive step");
  if (format === "integer" && !limits.every(Number.isSafeInteger)) throw TypeError("Expected whole limits and a whole step");
  return given({ profile: format === "default" ? undefined : format, unit, from, min, max, step, words });
}

const members = (kind?: Kind): readonly Kind[] => !kind || kind.literal === null ? [] : kind.optional ? members(kind.optional) : kind.union?.flatMap(members) ?? [kind];
const kindsAt = (kind: Kind | undefined, [step, ...rest]: Path = []): readonly Kind[] => members(kind).flatMap(kind =>
  step === undefined || kind.type === "vector" ? [kind] : kindsAt(kind.fields?.[step] ?? kind.items, rest));
const saidOf = (key: string, path?: Path) => kindsAt(media().kindOf(key), path);
const numeric = (key: string, path?: Path) => saidOf(key, path).find(({ type }) => type === "number" || path && type === "vector");
const textOf = (key: string) => saidOf(key).find(({ type }) => type === "string");
const formatFor = (unit?: string) => unit === "%" ? "percentage" : unit === "s" ? "duration" : undefined;
function ruled({ min, max, step, unit }: Partial<Shape> = {}, own: Limits & { readonly words?: boolean }, base: Limits = {}) {
  const { format = formatFor(own.unit ?? unit), ...rest } = own, timed = format === "percentage" || format === "duration";
  if (timed && ["%", "s"].includes(rest.unit ?? "")) delete rest.unit;
  return numberRules({ ...base, ...given({ min, max, step, ...!timed && { unit }, ...given(rest), format }) });
}
const rulesOf = (key: string, { path, ...own }: Limits & { readonly path?: Path; readonly words?: boolean }, base?: Limits) => ruled(numeric(key, path), own, base);

const printedText = (value: unknown, kind?: Kind) => typeof value === "string" && kind?.address !== undefined ? media().printed(value, !kind.address.endsWith(":")) : value;
const singleAddress = (kind?: Kind) => kind?.address?.endsWith(":") && media().picker(kind.address, kind.save) === "single" ? { options: ["", kind.address], labels: ["Off", "On"] } : undefined;
const endingsOf = (key: string) => media().fileFilters(textOf(key)?.address ?? "");
function chosen(key: string, { endings, refresh }: { readonly endings?: readonly string[]; readonly refresh?: boolean } = {}): Press | undefined {
  if (refresh) return press("action", { name: "$gemma.again" });
  const { address, save } = textOf(key) ?? {};
  if (!address) return;
  if (address === "/") return press("folder", { binding: key });
  if (!address.endsWith(":")) {
    const filters = endingsOf(key);
    return save ? press("target", { binding: key, endings: endings ?? filters.flatMap(([, names]) => names) }) : press("file", { binding: key, filters });
  }
  const of = media().picker(address, save);
  if (of === "channel") return press("channel", { binding: key });
  if (of === "line" || of === "single") return;
  const choices = saidOf(key).flatMap(({ address, save }) => {
    if (!address?.endsWith(":")) return [];
    const of = media().picker(address, save);
    return of === "channel" || of === "line" || of === "single" ? [] : [{ of, prefix: address }];
  });
  return press("device", { binding: key, choices });
}

function emptyOf({ type, choices }: Press & { readonly choices?: readonly { readonly prefix: string }[] }, value: unknown) {
  if (type === "device" && choices?.[0]?.prefix === "sound:") return value === "sound:" ? "System default" : "No device";
  return type === "device" ? "Choose a device" : type === "channel" ? "Choose a channel" : "From the project folder";
}

function press<T extends string, M extends object>(type: T, more: M) {
  const action = { type, ...more };
  presses.add(action);
  return action;
}

function stripOf(binding: string, { options, labels, label, width }: { readonly options: readonly Literal[]; readonly labels: readonly string[]; readonly label?: string; readonly width: number }): Select {
  return { binding, label, width, groups: [{ keys: options.map((option, i) => ({ option, print: labels[i] })) }] };
}
