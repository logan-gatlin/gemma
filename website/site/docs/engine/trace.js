const plainly = value => value !== null && typeof value === "object" && Object.getPrototypeOf(value) === Object.prototype;

export function tracer() {
  const made = new WeakMap(), patched = new WeakSet(), faces = new WeakMap();

  function lines(error, file) {
    const stack = String(error?.stack ?? ""), mark = "./" + file + ":", found = [];
    for (let at = stack.indexOf(mark); at >= 0; at = stack.indexOf(mark, at + 1)) {
      const line = parseInt(stack.slice(at + mark.length));
      if (!found.includes(line)) found.push(line);
    }
    return found;
  }
  const here = file => lines(new Error(), file);
  const mark = (thing, lines) => {
    if (thing !== null && typeof thing === "object" && lines.length && !made.has(thing)) made.set(thing, lines);
    return thing;
  };

  function pens(args, file) {
    const { draw } = args;
    const watch = fn => (...given) => {
      const { commands, layers } = draw, from = commands.length, under = layers.length, result = fn(...given);
      const lines = here(file);
      for (const command of commands.slice(from)) mark(command, lines);
      for (const layer of layers.slice(under)) mark(layer, lines);
      return result;
    };
    const known = new Map();
    const pen = new Proxy(draw, {
      get(target, key) {
        const value = target[key];
        if (typeof value !== "function") return value;
        if (!known.has(key)) known.set(key, watch(value.bind(target)));
        return known.get(key);
      },
      set: (target, key, value) => { target[key] = value; return true; },
    });
    return Object.fromEntries(Object.entries(args).map(([key, value]) => [key, key === "draw" ? pen : typeof value === "function" ? watch(value) : value]));
  }

  const painter = (paint, file) => (...args) => paint(...args.map(arg => plainly(arg) && arg.draw?.commands ? pens(arg, file) : arg));

  function watched(tools, file) {
    const known = new Map();
    return new Proxy(tools, {
      get(_, key) {
        const value = tools[key];
        if (typeof value !== "function") return value;
        if (known.get(key)?.value !== value) known.set(key, { value, call: (...given) => {
          const ready = given.map(arg => typeof arg === "function" ? painter(arg, file)
            : plainly(arg) && Object.values(arg).some(part => typeof part === "function") ? Object.fromEntries(Object.entries(arg).map(([key, part]) => [key, typeof part === "function" ? painter(part, file) : part])) : arg);
          return mark(value(...ready), here(file));
        } });
        return known.get(key).call;
      },
    });
  }

  function kept(gp) {
    const element = Object.getPrototypeOf(gp.div());
    if (patched.has(element)) return;
    patched.add(element);
    const { build } = element;
    element.build = function (...room) {
      const data = build.apply(this, room);
      if (made.has(this)) made.set(data, made.get(this));
      return data;
    };
  }

  function told(widgets) {
    const found = {};
    const put = (at, thing) => {
      const lines = thing && typeof thing === "object" && made.get(thing);
      if (lines) found[at] = [...new Set([...found[at] ?? [], ...lines])];
    };
    const part = (data, at) => {
      put(at, data);
      data.canvas?.commands.forEach((command, i) => put(`${at}#${i}`, command));
      data.children?.forEach((child, i) => part(child, `${at}.${i}`));
    };
    const widget = (thing, path) => {
      put(path, thing);
      if (thing?.type === "ports") return widget(thing.widget, path);
      if (thing?.root) part(thing.root, path + ":");
      if (thing?.face) part(thing.face, path + ":~");
      thing?.children?.forEach?.((child, i) => widget(child, `${path}/${i}`));
    };
    widgets.forEach((thing, i) => widget(thing, String(i)));
    return found;
  }

  function read(values, file, reads) {
    if (!values || typeof values !== "object") return values;
    return new Proxy(values, { get(target, key) {
      if (typeof key === "string" && Object.hasOwn(target, key)) for (const line of here(file)) if (!reads[key]?.includes(line)) (reads[key] ??= []).push(line);
      return target[key];
    } });
  }

  function displayed(note, face) {
    if (Array.isArray(face)) note.parts = told(face);
    else if (face && typeof face === "object") faces.set(face, note);
    return face;
  }

  function toolkit(kit) {
    return { ...kit, whole(face) {
      const card = kit.whole(face), note = faces.get(face);
      if (card && note) note.parts = told([card]);
      return card;
    } };
  }

  return { watched, kept, displayed, toolkit, read, lines };
}

const exact = new Intl.NumberFormat("en", { maximumSignificantDigits: 4, useGrouping: false });
export function brief(value, room = 90) {
  if (value === undefined) return "";
  if (typeof value === "number") return exact.format(value).replace("∞", "Infinity");
  if (typeof value === "string") return JSON.stringify(value.length > room ? value.slice(0, room) + "…" : value);
  if (value === null || typeof value !== "object") return String(value);
  if ("width" in value && "height" in value && "data" in value) return `a picture, ${value.width} × ${value.height}`;
  const list = Array.isArray(value) || ArrayBuffer.isView(value), items = list ? Array.from(value).map(item => ["", { value: item }]) : Object.keys(value).map(key => [/^[\w$]+$/.test(key) ? key + ": " : JSON.stringify(key) + ": ", Object.getOwnPropertyDescriptor(value, key)]), shown = [];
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
