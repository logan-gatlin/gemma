function writing(binding: string, label: string, { rows, language, help, hint }: Writing) {
  const page = language ? { size: 12, monospace: true, wrap: false, footer: false, hint: hint ?? "Edit code…" } : { hint };
  return given({ binding, label, language, help, page: given({ rows: rows ?? (language ? 4 : 5), ...page }) });
}
const { fieldFor, optionsOf, lineOf, onlyNamed, knobFor, ...parts } = (() => {
  interface Dress { readonly bare?: boolean; readonly color?: string; readonly size?: number; readonly align?: Align }
  type Sort = "color" | "choice" | "number" | "vector" | "text" | "screen" | "words";
  type Spot = ReturnType<typeof spotOf>;
  type Making = (spot: Spot, label: string, width: number, height: number | undefined, own: Writing, dress: Dress) => Made;
  const leastPane = 56, line = fieldSize.height, tall = 22, usual = fieldSize.width;

  const inside = (kinds: readonly Kind[], [step, ...rest]: readonly string[]): readonly Kind[] =>
    step === undefined ? kinds : inside(kinds.flatMap(kind => kind.type === "vector" ? [{ ...kind, type: "number", names: undefined } as Kind] : members(kind.fields?.[step] ?? kind.items)), rest);
  const sorts: readonly (readonly [Sort, (kind: Kind) => boolean])[] = [
    ["color", ({ name }) => name === "color"], ["choice", ({ type, literal }) => type === "boolean" || literal !== undefined], ["number", ({ type }) => type === "number"], ["vector", ({ type }) => type === "vector"],
    ["text", ({ type }) => type === "string" || type === "address"], ["screen", ({ type, name }) => ["texture", "sound", "mesh"].includes(type) || name === "drawing"],
  ];
  function sortOf(kinds: readonly Kind[], value: unknown): Sort {
    const sure = kinds.length && sorts.find(([, test]) => kinds.every(test));
    if (sure) return sure[0];
    if (typeof value === "number") return "number";
    if (typeof value === "boolean") return "choice";
    if (typeof value === "string") return "text";
    return screenOf(value) ? "screen" : value == null ? sorts.find(([sort, test]) => sort !== "choice" && sort !== "screen" && kinds.some(test))?.[0] ?? "words" : "words";
  }
  function fitting(kinds: readonly Kind[], value: unknown) {
    if (kinds.length < 2) return kinds;
    const fit = kinds.filter(({ type, length, fields }) => {
      if (Array.isArray(value)) return type === "vector" && length === value.length;
      if (!fields || !value || typeof value !== "object") return type === typeof value;
      return Object.entries(fields).every(([key, field]) => {
        if (!Object.hasOwn(value, key)) return !!field.optional;
        if (field.type !== "vector" || field.length === undefined) return true;
        const part = Reflect.get(value, key);
        return Array.isArray(part) && part.length === field.length;
      });
    });
    return fit.length ? fit : kinds;
  }
  function spotOf(name: string, fallback?: unknown) {
    const card = currentCard(), place = placeOf(name), { key, path, output } = place, at = path ? writePath(path) : "", actual = valueAt(card.value(key, output, true), at), value = fallback === undefined ? actual : actual ?? fallback, types = inside(members(card.kind(key, output)), path ?? []);
    const argument = !output && card.args.includes(key);
    const kinds = argument && sortOf(types, null) === "choice" ? types : fitting(types, value);
    const sizes = argument && types.some(kind => kind.type === "vector" && kind.length !== types[0].length);
    const json = argument && (sizes || !sorts.some(([sort, test]) => sort !== "screen" && types.length && types.every(test)));
    const sort: Sort = json ? "words" : sortOf(kinds, value);
    return { ...place, name, at, kinds, value, sort, argument, defaulted: argument && card.defaults.includes(key), driven: output || card.wired(key) || !card.held(key), port: output || Object.hasOwn(card.inputs, key) };
  }
  const onlyNamed = (name: string) => {
    const { inputs, groups, group, kind } = currentCard(), key = groups.includes(name) ? group(name).members[0] : name;
    return !key || Object.hasOwn(inputs, key) && sortOf(members(kind(key)), null) === "screen";
  };

  function optionsOf(kinds: readonly Kind[], names?: readonly string[]) {
    const options = kinds.flatMap(({ literal, type }) => literal !== undefined ? [literal] : type === "boolean" ? [false, true] : []);
    return { options, labels: options.map((option, i) => names?.[i] ?? (typeof option === "boolean" ? option ? "On" : "Off" : String(option))) };
  }

  const lay = (root: Data | Element, left: Length, top: number, width: Length, height: number) => new Element({ style: { position: "Absolute", inset: { left: length(left), top: length(top) }, size: { width: length(width), height: length(height) } }, children: root instanceof Element ? undefined : [root] }).children(root instanceof Element ? [root] : []);
  const laid = (parts: readonly Element[], width: number, height: number): Made => ({ width, height, root: new Element().sizeFull().children(parts) });
  function titled(label: string, width: number, made: Made): Made {
    if (!label) return made;
    const title = gp.text(label).truncate().fontSize(13).color(instruments.legend).style({ text: { line_height: length(16) } });
    return laid([lay(title, 0, 0, width, 16), lay(made.root, 0, tall, width, made.height)], width, made.height + tall);
  }

  const held = ({ key, at, path, output, driven }: Spot, more: object = {}): Edited | null | undefined => output ? undefined : driven ? null : given({ binding: key, path: at, below: pairs(belowOf({ key, path, output }), writePath), ...more });
  const pairs = <T, U>(value: T | undefined, use: (value: T) => U) => value === undefined ? undefined : use(value);
  const box = (width: number, height: number, root: Data): Made => ({ width, height, root });
  function number(spot: Spot, label: string, width: number, height: number, own: Writing, dress: Dress, peers?: Numbers, bind?: (paint: Repaint) => void): Data {
    const { value, kinds, name } = spot, kind = kinds.find(({ type }) => type === "number"), rules = ruled(kind, own), { span = kind?.span } = own;
    return pane(typeof value === "boolean" ? Number(value) : value ?? null, held(spot, { rules }), { ...dress, key: name, label, width, height, span, peers, unit: rules.unit, format: rules.profile, ...spot.defaulted && { hint: "Default", align: "end" } }, bind).root;
  }
  const makings: Record<Sort, Making> = {
    number(spot, label, width, height = line, own, dress) {
      const { key, output, driven, path, value } = spot;
      let gauge: Gauge | undefined;
      const bind = driven && !path && isNumber(value) ? (paint: Repaint) => { gauge = { key, output, paint }; } : undefined;
      const root = number(spot, label, width, height, own, dress, undefined, bind);
      return { width, height, root, gauge };
    },
    vector({ kinds: [kind], ...spot }, label, width, height = line, own, dress) {
      const { length: count = 0, names = [] } = { ...kind, ...given(own) } as Shape, wide = (width - (count - 1) * spacing.joined) / count, values = Array.isArray(spot.value) ? spot.value as Numbers : [], part = { ...kind, type: "number", span: undefined } as Kind;
      return titled(label, width, laid(Array.from({ length: count }, (_, i) => {
        const path = [...spot.path ?? [], String(i)], one = { ...spot, name: `${spot.name}.${i}`, path, at: writePath(path), kinds: [part], value: values[i] };
        return lay(number(one, names[i] ?? "XYZW"[i] ?? String(i), wide, height, own, dress, values), `${100 * i * (wide + spacing.joined) / width}%`, 0, `${100 * wide / width}%`, height);
      }), width, height));
    },
    choice(spot, label, width, height = line, own) {
      const { kinds, key, at, value, output, driven } = spot, omit = Reflect.get(own, Symbol.for("gemma.omit"));
      const { names = kinds.find(({ type }) => type === "boolean")?.names } = own;
      const { options, labels } = optionsOf(omit === undefined ? kinds : kinds.filter(kind => kind.literal !== omit), names);
      if (output && (!options.length || kinds.every(kind => kind.type === "boolean"))) return box(width, height, instruments.face(width, height, p => {
        p.well(0, 0, width, height);
        if (label) paintLabel(p.draw, paneEdge, height / 2 + 0.364 * labelSize, label);
        p.lamp(value, width - 17, height / 2);
      }).build(width, height));
      if (spot.defaulted) label = label ? label + " (Default)" : "Default";
      const keys = stripOf(output ? ">" + key : key, { options, labels, label, width });
      return select({ ...keys, rows: Reflect.get(own, Symbol.for("gemma.choiceRows")), ...at && { path: at, whole: currentCard().value(key) }, inset: besides(keys, width) }, value, driven, driven ? undefined : faultIn(currentCard().refused, key)) as Made;
    },
    text(spot, label, width, height, { hint = spot.kinds.find(({ hint }) => hint)?.hint, ...own }, dress) {
      if (spot.defaulted) hint = "Default";
      const { rows, language, help } = { ...spot.kinds.find(({ type }) => type === "string"), ...given(own) } as Shape, press = spot.output || spot.path ? undefined : chosen(spot.key, spot.kinds, Reflect.get(own, Symbol.for("gemma.picker")));
      if ((rows || language || help) && !spot.output && !spot.path) {
        const shows = Reflect.get(own, Symbol.for("gemma.clipboard"));
        const words = writing(spot.key, shows ? label : label || currentCard().label(spot.key), { rows, language, help, hint });
        Object.assign(words.page, { width }, shows && { sheet: true, shows });
        const code = language === "javascript" || language === "json";
        return box(width, code ? 56 : 19 * words.page.rows + (language ? 18 : shows ? 43 : 36), new Element({ words }).sizeFull().data);
      }
      const single = singleAddress(spot.kinds[0]);
      if (single) {
        if (spot.defaulted) label = label ? label + " (Default)" : "Default";
        const keys = stripOf(spot.key, { ...single, label, width });
        return select({ ...keys, inset: besides(keys, width) }, spot.defaulted ? null : spot.value ?? "", spot.driven) as Made;
      }
      const kind = spot.kinds.find(kind => kind.address && typeof spot.value === "string" && spot.value.startsWith(kind.address)) ?? spot.kinds[0];
      const edit = kind?.address === undefined ? held(spot) : held(spot, { rules: { words: true, address: kind.address } });
      const made = pane(printedText(spot.value, kind) ?? null, edit, { ...dress, key: spot.name, label, width, height, press, hint: hint ?? (press ? emptyOf(press, spot.value) : "") });
      return box(width, made.height, made.root);
    },
    color(spot, label, width, height = line) {
      const { context } = currentCard();
      return titled(label, width, { width, height, root: colors.box(context, spot.key, { width, height, path: spot.path, color: spot.value as Color | null ?? null, opens: true, connected: spot.driven }) });
    },
    screen(spot, label, width, height) {
      if (!spot.output) return laid(label ? [lay(gp.row().sizeFull().child(gp.text(label).fontSize(13).color(instruments.legend)), 0, 0, width, height ?? line)] : [], width, height ?? line);
      const high = height ?? Math.round(0.58 * width);
      return titled(label, width, { width, height: high, root: glass(spot.value, width, high) });
    },
    words(spot, label, width, height = line, own, dress) {
      const { value, kinds, name } = spot;
      if (spot.argument) {
        const text = spot.defaulted ? "" : JSON.stringify(value);
        const edit = held(spot, { text, rules: { words: true, json: true } });
        return box(width, height, pane(text, edit, { ...dress, key: name, label, width, height, hint: spot.defaulted ? "Default" : "JSON" }).root);
      }
      return box(width, height, pane(value ?? null, undefined, { ...dress, key: name, label, width, height, shape: kinds[0] }).root);
    },
  };

  function elastic(width: number, make: Seating["make"], { brings, ...more }: Partial<Seating> & { readonly brings?: Brought } = {}) {
    const element = new Element();
    element.seat = { width, make, least: leastPane, ...more }, element.brings = brings;
    return element;
  }
  const partOf = ({ key, path = [], output }: Place) => (output && currentCard().known(key) ? ">" : "") + [key, ...path].join(".");
  const broughtBy = ({ key, output }: Place): Brought => {
    const { inputs, outputs } = currentCard();
    return output ? { output: key } : given({ input: Object.hasOwn(inputs, key) ? key : undefined, output: outputs.includes(key) ? key : undefined });
  };
  function fieldFor(name: string, { label, ...own }: Writing, dress: Dress = {}): Element {
    const spot = spotOf(name, Reflect.get(own, Symbol.for("gemma.fallback"))), { key, path, output, port, sort } = spot, last = path?.at(-1), said = label ?? (last === undefined ? currentCard().label(key, output) : /^\d+$/.test(last) ? "" : last[0].toUpperCase() + last.slice(1));
    return elastic(usual, (width, height, name, words) => (name === "none" && sort === "screen" && !output ? makings.words : makings[sort])(spot, name === "none" || label === undefined && name === "rail" && port && !path ? "" : said, width, height, own, { ...dress, ...given({ size: pixelsOf(words?.font_size), color: words?.color as string | undefined }) }), {
      part: partOf(spot), lines: true, least: leastPane * (sort === "vector" ? spot.kinds[0].length ?? 1 : 1),
    });
  }

  function row(name: string, options: Writing, removable: boolean): Element {
    const card = currentCard(), part = fieldFor(name, options);
    part.brings = { input: name };
    if (!removable || card.wired(name) || !card.held(name)) return part;
    const { make, part: own } = part.seat!, cross = 24;
    return elastic(usual, (width, height, printed) => {
      const made = make(width - cross, height, printed);
      return laid([lay(made.root, 0, 0, width - cross, made.height), lay(instruments.crossKey({ [name]: undefined }, cross, line) as Element, width - cross, 0, cross, line)], width, made.height);
    }, { brings: part.brings, part: own });
  }
  function field(name: string, options: Writing = {}): Element {
    const card = currentCard();
    const slot = card.slots && Object.hasOwn(card.slots, name) ? card.slots[name] : undefined;
    if (slot) {
      const pocket = (child?: string) => new Element({ mount: { field: name, mode: "slot", ...child && { child } } });
      if (!slot.rack) return pocket(slot.items[0]?.node);
      return gp.row().gap(0).children([...slot.items.map(item => pocket(item.node)), pocket()]);
    }
    if (!card.groups.includes(name)) {
      const part = fieldFor(name, options);
      const place = placeOf(name);
      if (place.output || Object.hasOwn(card.inputs, place.key)) part.brings = broughtBy(place);
      return part;
    }
    const { members: keys, min = 0, shape } = card.group(name), rows = keys.map(member => row(member, options, keys.length > min));
    const add = sortOf(members(shape), null) === "color";
    if (!card.vacant.includes(name)) rows.push(elastic(usual, (width, height = line) => {
      const root = new Element().sizeFull();
      if (add) root.onPress(press("add", { name }));
      return { width, height, root };
    }, { brings: { input: name, add } }));
    return kit.column(...rows) as Element;
  }

  const glass = (value: unknown, width: number, height: number) => painted(width, height, p => {
    p.rect(0, 0, width, height, "glass");
    p.show(value, 5, 5, width - 10, height - 10);
  });
  const screen = (value: unknown, { width, height }: Partial<Size> = {}) => {
    const part = elastic(usual, (width, height = Math.round(0.58 * width)) => ({ width, height, root: glass(value, width, height) }));
    if (width !== undefined) part.width(width);
    return height === undefined ? part : part.height(height);
  };
  const readout = (value: unknown, { label, fill = "glass", stroke, radius, lift, glow, size = 15, ...look }: PenLook = {}) => elastic(usual, (width, height = Math.max(line, Math.round(1.9 * size))) => {
    const from = label ? Math.min(labelWidth(label), labelRoom(width)) + labelGap : 0;
    return { width, height, root: painted(width, height, p => {
      p.rect(0, 0, width, height, given({ fill, stroke, radius, lift, glow }));
      if (label) p.show(label, paneEdge, 0, from, height, { size: labelSize, align: "start", color: "quiet" });
      p.show(value, paneEdge + from, 0, width - 2 * paneEdge - from, height, { align: "end", size, ...look });
    }) };
  });

  function numberAt(name: string) {
    const spot = spotOf(name), kind = spot.kinds.find(({ type }) => type === "number"), { span: [low, high] = [kind?.min, kind?.max] } = kind ?? {}, value = isNumber(spot.value) ? spot.value : null;
    return { ...spot, low, high, value, rules: ruled(kind, {}), pull: (press: Press): Act | undefined => spot.driven ? undefined : { ...press, ...spot.at && { path: spot.at } } };
  }
  const pulled = (element: Element, drag: Act | undefined) => {
    if (drag) element.data.drag = drag;
    else element.locked();
    return element;
  };
  const knobFor = (name: string): Element => {
    const place = numberAt(name), { low, high, value, rules, driven, pull, key } = place;
    return elastic(knobSize, (width, height = width) => {
      const side = Math.min(width, height);
      let gauge: Gauge | undefined;
      const face = instruments.swapped(name, driven, () => knobFace(value, [low, high], side).cursor("ns-resize"), () => {
        const { root, paint } = meterFace(value, [low, high], side);
        if (driven && !place.path && isNumber(value)) gauge = { key, output: place.output, paint };
        return root;
      });
      const root = pulled(face, pull(press("scrub", { binding: key, rules })));
      if (width === height) return { width, height, root, gauge };
      return laid([lay(root.sizeFull(), (width - side) / 2, (height - side) / 2, side, side)], width, height);
    }, { least: knobSize, part: partOf(place) });
  };
  const knob = (name: string) => {
    const part = knobFor(name);
    part.brings = broughtBy(placeOf(name));
    return part;
  };
  const fader = (name: string) => {
    const place = numberAt(name), { low = 0, high = 1, value, rules, driven, pull, key } = place, share = value === null ? 0 : (value - low) / (high - low), middle = low < 0 && high > 0 ? low / (low - high) : 0;
    return elastic(usual, width => {
      const free = () => colors.slider(share, (draw, x, y, w, h) => draw.rect(x + w * Math.min(share, middle), y + h / 2 - 1.5, w * Math.abs(share - middle), 3, { radius: 1.5, fill: instruments.amber }), { width, off: value === null });
      const face = instruments.swapped(name, driven, free, () => colors.level(value === null ? null : share, width, middle));
      if (!driven) face.data.edit = given({ binding: key, path: place.at || undefined, rules });
      return { width, height: 40, root: pulled(face, pull(press("slide", { binding: key, rules: { ...rules, min: low, max: high, rail: colors.railOf(width) } }))) };
    }, { brings: broughtBy(place), part: partOf(place) });
  };
  const wheel = (name: string) => {
    const spot = spotOf(name), { key, at, value, driven } = spot, shade = Array.isArray(value) ? colors.split(value as unknown as Color) : null;
    const { side, gap, strip } = colors, usual = side + gap + strip;
    return elastic(usual, (width, height) => {
      const scale = Math.min(width / usual, (height ?? Infinity) / side), high = side * scale, left = (width - usual * scale) / 2;
      const [dial, bar] = colors.mixing(shade, part => !driven && press("action", { name: "$gemma.color", data: given({ binding: key, part, path: at || undefined, scale }) }), driven, name);
      return laid([lay(dial.sizeFull(), left, 0, high, high), lay(bar.sizeFull(), left + (side + gap) * scale, 0, strip * scale, high)], width, high);
    }, { brings: broughtBy(spot), least: usual, part: partOf(spot) });
  };
  const lineOf = (name: string) => fieldFor(name, {}).seat!;
  return { field, fieldFor, optionsOf, lineOf, onlyNamed, screen, readout, knob, knobFor, fader, wheel };
})();
