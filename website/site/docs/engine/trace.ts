import type { Body, Card, Core, Results, Toolkit } from "../../../../src/types.ts";

type Call = (...args: unknown[]) => unknown;
type Lines = Record<string, number[]>;
interface Draw { commands: unknown[]; layers: unknown[] }
interface Painting { draw: Draw }
export interface Trace { reads: Lines; parts?: Lines; fell?: number[]; got?: Results; gave?: Results }
const callable = (value: unknown): value is Call => typeof value === "function";
const plainly = (value: unknown): value is Record<string, unknown> => value !== null && typeof value === "object" && Object.getPrototypeOf(value) === Object.prototype;

export function tracer() {
  const made = new WeakMap<object, number[]>(), patched = new WeakSet<object>(), faces = new WeakMap<object, Trace>();

  function lines(error: unknown, file: string) {
    const stack = String(error instanceof Error ? error.stack ?? "" : ""), mark = "./" + file + ":", found: number[] = [];
    for (let at = stack.indexOf(mark); at >= 0; at = stack.indexOf(mark, at + 1)) {
      const line = parseInt(stack.slice(at + mark.length));
      if (!found.includes(line)) found.push(line);
    }
    return found;
  }
  const here = (file: string) => lines(new Error(), file);
  const mark = (thing: unknown, lines: number[]) => {
    if (thing !== null && typeof thing === "object" && lines.length && !made.has(thing)) made.set(thing, lines);
    return thing;
  };

  function pens(args: Painting, file: string) {
    const { draw } = args;
    const watch = (fn: Call): Call => (...given) => {
      const { commands, layers } = draw, from = commands.length, under = layers.length, result = fn(...given);
      const lines = here(file);
      for (const command of commands.slice(from)) mark(command, lines);
      for (const layer of layers.slice(under)) mark(layer, lines);
      return result;
    };
    const known = new Map<PropertyKey, Call>();
    const pen = new Proxy(draw, {
      get(target, key) {
        const value: unknown = Reflect.get(target, key);
        if (!callable(value)) return value;
        if (!known.has(key)) known.set(key, watch(value.bind(target)));
        return known.get(key);
      },
      set: (target, key, value) => { return Reflect.set(target, key, value); },
    });
    return Object.fromEntries(Object.entries(args).map(([key, value]) => [key, key === "draw" ? pen : callable(value) ? watch(value) : value]));
  }

  const painting = (arg: unknown): arg is Painting => plainly(arg) && !!arg.draw && typeof arg.draw === "object" && "commands" in arg.draw && !!arg.draw.commands;
  const painter = (paint: Call, file: string): Call => (...args) => paint(...args.map(arg => painting(arg) ? pens(arg, file) : arg));

  function watched<T extends object>(tools: T, file: string) {
    const known = new Map<PropertyKey, { value: Call; call: Call }>();
    return new Proxy(tools, {
      get(_, key) {
        const value: unknown = Reflect.get(tools, key);
        if (!callable(value)) return value;
        if (known.get(key)?.value !== value) known.set(key, { value, call: (...given) => {
          const ready = given.map(arg => callable(arg) ? painter(arg, file)
            : plainly(arg) && Object.values(arg).some(part => typeof part === "function") ? Object.fromEntries(Object.entries(arg).map(([key, part]) => [key, callable(part) ? painter(part, file) : part])) : arg);
          return mark(value(...ready), here(file));
        } });
        return known.get(key)!.call;
      },
    });
  }

  function kept(gp: Core["gp"]) {
    const element: { build(...args: unknown[]): object } = Object.getPrototypeOf(gp.div());
    if (patched.has(element)) return;
    patched.add(element);
    const { build } = element;
    element.build = function (this: object, ...room: unknown[]) {
      const data = build.apply(this, room);
      if (made.has(this)) made.set(data, made.get(this)!);
      return data;
    };
  }

  function told(card: Card) {
    const found: Lines = {};
    const put = (at: string, thing: unknown) => {
      const lines = thing !== null && typeof thing === "object" && made.get(thing);
      if (lines) found[at] = [...new Set([...found[at] ?? [], ...lines])];
    };
    const part = (data: Body, at: string) => {
      put(at, data);
      data.canvas?.commands.forEach((command, i) => put(`${at}#${i}`, command));
      data.children?.forEach((child, i) => part(child, `${at}.${i}`));
    };
    put("0", card);
    part(card.root, "0:");
    if (card.face) part(card.face, "0:~");
    return found;
  }

  function read<T>(values: T, file: string, reads: Lines): T {
    if (!values || typeof values !== "object") return values;
    return new Proxy(values, { get(target, key) {
      if (typeof key === "string" && Object.hasOwn(target, key)) for (const line of here(file)) if (!reads[key]?.includes(line)) (reads[key] ??= []).push(line);
      return Reflect.get(target, key);
    } });
  }

  function displayed<T>(note: Trace, face: T) {
    if (face && typeof face === "object") faces.set(face, note);
    return face;
  }

  function toolkit(kit: Toolkit): Toolkit {
    return { ...kit, whole(face) {
      const card = kit.whole(face), note = face && typeof face === "object" ? faces.get(face) : undefined;
      if (card && note) note.parts = told(card);
      return card;
    } };
  }

  return { watched, kept, displayed, toolkit, read, lines };
}

const exact = new Intl.NumberFormat("en", { maximumSignificantDigits: 4, useGrouping: false });
export function brief(value: unknown, room = 90): string {
  if (value === undefined) return "";
  if (typeof value === "number") return exact.format(value).replace("∞", "Infinity");
  if (typeof value === "string") return JSON.stringify(value.length > room ? value.slice(0, room) + "…" : value);
  if (value === null || typeof value !== "object") return String(value);
  if ("width" in value && "height" in value && "data" in value) return `a picture, ${value.width} × ${value.height}`;
  const list = Array.isArray(value) || ArrayBuffer.isView(value), items: [string, PropertyDescriptor][] = list ? Array.from("length" in value ? value : []).map(item => ["", { value: item }]) : Object.keys(value).map(key => [/^[\w$]+$/.test(key) ? key + ": " : JSON.stringify(key) + ": ", Object.getOwnPropertyDescriptor(value, key)!]), shown: string[] = [];
  let left = room;
  for (const [key, { get, value: item }] of items) {
    const text = key + (get ? "…" : brief(item, left));
    if ((left -= text.length + 2) < 0 && shown.length) {
      shown.push("…");
      break;
    }
    shown.push(text);
  }
  const text = shown.join(", ");
  return list ? `[${text}]` : text ? `{ ${text} }` : "{}";
}
