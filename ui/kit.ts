const GAP = 7;

function slotBox(field: string, child: string) {
  return new Element({ mount: { field, child, mode: "box" } });
}

function grips(parts: readonly Data[]) {
  const { slots } = currentCard();
  if (!slots) return [];
  const shown = new Set<string>(), children = new Set<string>();
  function visit(part: Data) {
    if (part.mount) {
      if (part.mount.child) children.add(part.mount.child);
      else shown.add(part.mount.field);
    }
    part.children?.forEach(visit);
  }
  parts.forEach(visit);
  const missing: Data[] = [];
  for (const [field, slot] of Object.entries(slots)) {
    for (const { node } of slot.items) if (!children.has(node)) missing.push({ mount: { field, child: node, mode: "grip" } });
    if (!slot.items.length && !shown.has(field)) missing.push({ mount: { field, mode: "grip" } });
  }
  return missing;
}

function naturalOf({ data: { style, holds }, seat, room, items }: Element): number {
  const own = pixelsOf((style?.size as { readonly width?: string } | undefined)?.width) ?? room ?? seat?.width;
  if (own !== undefined || !holds) return own ?? 0;
  const widths = items.map(naturalOf);
  return holds === "row" ? widths.reduce((sum, width) => sum + width, GAP * (widths.length - 1)) : Math.max(0, ...widths);
}
function arranged(box: Element, build: (child: Element, i: number) => Data): Data[] {
  const { holds } = box.data, across = holds === "row", room = across ? 0 : naturalOf(box), made: Data[] = [];
  let low = true;
  const put = (child: Element, i: number) => {
    child.railed = holds === "face" || box.railed;
    if (!across) {
      if (child.seat || child.data.holds && child.data.holds !== "row") child.room = child.seat?.least === child.seat?.width && child.seat ? undefined : Math.max(room, naturalOf(child));
    }
    const data = build(child, i), size = data.style?.size as { readonly width?: string; readonly height?: string } | undefined, before = low;
    low = parseFloat(size?.height ?? "") <= fieldSize.height;
    const gap = !i ? 0 : across || before && low ? GAP : 2 * GAP;
    data.style = addStyle({ ...!across && size?.width?.endsWith("px") && { align_self: "Center" }, ...gap && { margin: across ? { left: length(gap) } : { top: length(gap) } } }, data.style ?? {});
    made.push(data);
  };
  for (const child of box.items) {
    const key = child.brings?.input;
    if (key && currentCard().hidden[0].get(key) === false && currentCard().groups.includes(key)) continue;
    put(child, made.length);
  }
  if (holds === "face") {
    const { stray, shown } = currentCard();
    for (const name of unseen()) put(parts.field(name), made.length);
    for (const name of stray) if (!shown.has(name)) {
      const blank = gp.div().center().size(room || fieldSize.width, fieldSize.height).rounded(corners.control).bg("#c4cccb").border(1, "#adb6b6")
        .child(gp.div().size(10, 1.4).bg("#8f9998"));
      put(blank.ports({ input: name }), made.length);
    }
  }
  return made;
}
function unseen() {
  const { inputs, groups, vacant, stray, group, shown, hidden } = currentCard();
  const open = (name: string) => !shown.has(name) && !hidden[0].has(name) && !vacant.includes(name) && !stray.includes(name) && !onlyNamed(name);
  if (!groups.length) return Object.keys(inputs).filter(open);
  const lists = groups.map(name => [name, group(name).members] as const), grown = new Set(lists.flatMap(([, members]) => members));
  return [...Object.keys(inputs).filter(name => !grown.has(name) && open(name)),
    ...lists.flatMap(([name, members]) => [name, ...members].some(key => shown.has(key)) ? members.filter(open) : [name, ...members].some(open) ? [name] : [])];
}
function sendLamp(control?: string) {
  const lamp = (on: boolean) => kit.canvas(22, 28, p => p.show(on, 0, 0, 22, 28, { color: "hand" }));
  return gp.div().relative().size(22, 28).children([lamp(false), lamp(true).absolute().inset(0).opacity(0).sent(look => look.opacity(1), control)]);
}

const { kit, whole, standard } = (() => {
  const { linear } = gp, RING = 14, RAIL = 68, BARE = 38, HEAD = 32, MARGIN = 17, INK = "#292e32";
  const collars = { required: "#e0661a", override: "#14958a", optional: null, output: "#7a55cc" };
  const shade = (y: number, blur: number, color: string, spread = 0) => ({ color, offset: { x: 0, y }, blur_radius: blur, spread_radius: spread, inset: false });
  const lifted = (...shades: ReturnType<typeof shade>[]) => ({ box_shadow: shades });

  const discs = [[12.5, "#636a6e", "#353b3f"], [11.4, "#edf0ee", "#8e9698"], [9.1, "#676e72", "#e7ebea"], [7.6, "#141a1e", "#50595e"], [6, "#1b2327", "#1b2327"]] as const;
  const socket = () => gp.canvas(({ draw }) => {
    for (const [radius, from, to] of discs) draw.circle(RING + 0.5, RING + 0.5, radius, { fill: linear(from, to) });
  }, { width: 2 * RING + 1, height: 2 * RING + 1 });
  function shows(box: Element, what: NonNullable<Data["shows"]>["what"], port?: string) {
    const { key, input } = port === undefined ? {} as Partial<ReturnType<typeof endOf>> : endOf(port);
    box.data.shows = given({ what, port: key, input });
    return box;
  }
  function still(box: Element) {
    box.built = currentCard().still(box.build());
    return box;
  }
  const bare = <T extends Box>(look: T) => look.bg("#00000000").style(lifted(shade(1.35, 1.755, "#03070b8f", -2)));

  function ring(name: string, toward?: Toward) {
    const { key, input } = endOf(name), color = collars[input ? currentCard().inputs[key] ?? "optional" : "output"], disc = <T extends Box>(look: T, more: number) => look.size(2 * (RING + more)).rounded(RING + more).style({ margin: edges(-more) });
    const box = disc(gp.div().center().shrink(0), 0.5).port(name, toward).child(socket());
    box.data.shut = styleOf(bare);
    return (color ? box.bg(color) : bare(box)).hover(look => color ? disc(look, 1.75) : disc(look, 1.75).bg("#5f6a72"));
  }

  const engraved = [[1, "#ffffffcf"], [0, "#999f9f"]] as const;
  const engrave = <T extends Box>(box: T, x: number) => box.children(engraved.map(([y, color]) => gp.div().absolute().left(x).right(x).top(y).bottom(-y).rounded(0.75).bg(color)));
  const groove = () => engrave(gp.div().absolute().width(0).top(HEAD + 5).bottom(15), -0.75);
  const grip = () => gp.row().justifyCenter().size(2 * RING, 11).gap(2.5).children(Array.from({ length: 5 }, () => engrave(gp.div().relative().size(1.5, 11), 0)));
  const icon = () => gp.div().center().size(23).shrink(0).rounded(host.corners.control).bg(linear("#161c1f", "#3a4246")).style(lifted(shade(1, 0.5, "#ffffffd0"))).child(shows(gp.div().size(16), "icon"));
  const headed = (state: readonly Box[], least: number) => gp.row().flex1().minWidth(0).gap(6.5).children([
    shows(gp.div().flex1().minWidth(0).style({ text: { font_family: "title", font_weight: 700, font_size: "16px" } }), "title"),
    shows(gp.row().minWidth(least).shrink(0).style({ justify_content: "FlexEnd" }).gap(6.5).children(state), "state"),
  ]);
  const words = (name: string) => shows(gp.div().width(RAIL - 5).style({ margin: { top: "-0.75px", bottom: "0.75px" }, text: { font_size: "10.5px", line_height: "12px", font_weight: 500, color: host.legend } })
    .hover(look => look.color("#105ea2")), "words", name);

  function held(parts: readonly Given[], holds: "face" | "row" | "column") {
    const across = holds === "row", box = new Element({ holds });
    return box.style({ display: "Flex", flex_direction: across ? "Row" : "Column", ...across && { align_items: "Center", justify_content: "Center" } }).children(parts.filter(part => !!part));
  }

  const shells = new Map<string, Shell>();
  function cased(sides: readonly (readonly string[])[], pocket: boolean): Shell {
    const rails = sides.map(names => names.length ? RAIL : BARE), hubs = rails.map(rail => 35.5 - (RAIL - rail) / 2), [left, right] = rails.map(rail => rail + GAP);
    const layer = (inset: number, bottom: number, from: string, to: string) => gp.div().absolute().inset(inset).bottom(bottom).rounded(16 - inset).bg(linear(from, to));
    const socketed = sides.flatMap((names, side) => names.map(name => {
      const port = side ? ">" + name : name, box = gp.div().itemsCenter().absolute().top(0).children([ring(port), words(port)]), at = hubs[side] - (RAIL - 5) / 2;
      box.data.rides = true;
      return side ? box.right(at) : box.left(at);
    }));
    const card = gp.div().relative().style({ ...lifted(shade(3, 4, "#0000009c"), shade(9, 15, "#00000070")) }).rounded(16).bg("#1e2225").color(INK);
    const before = [
      layer(0, 2, "#ffffff", "#767d80"),
      layer(1, 3.5, "#f8f9f6", "#9ca2a4").border(0.75, "#22283060"),
      layer(3, 6, "#e9eae7", "#c1c6c7").border(0.8, "#ffffff74"),
      ...pocket ? [] : [groove().left(rails[0]), groove().right(rails[1])],
      gp.row().relative().height(HEAD).shrink(0).gap(6.5).style({ mouse_cursor: "OpenHand", padding: { top: "9px", left: length(hubs[0] - RING), right: length(hubs[1] - RING) } }).children([
        gp.row().justifyCenter().width(2 * RING).shrink(0).style({ margin: { right: length(left - hubs[0] - RING - 6.5) } }).child(icon()),
        headed([grip()], right - hubs[1] + RING - 6.5),
      ]),
    ];
    const body = held([], "column").style({ min_size: { width: length(116 + left + right) }, padding: { left: length(left), right: length(right), top: length(MARGIN), bottom: length(MARGIN) } });
    return { look: card.data.style!, before: before.map(still), after: socketed.map(still), body: { style: currentCard().still(body.data.style!), holds: "face" } };
  }

  class Plate extends Element {
    readonly parts: readonly Given[];
    constructor(parts: readonly Given[]) {
      super();
      this.parts = parts;
    }
    override build(width?: number, height?: number, depth?: number, at?: string): Data {
      if (!this.shell) mount(this, this.parts);
      return super.build(width, height, depth, at);
    }
  }
  const plate = (...parts: readonly Given[]) => new Plate(parts);
  function mount(card: Element, parts: readonly Given[]) {
    const { inputs, vacant, groups, outputs, gone, ends } = currentCard(), own: Set<string>[] = [new Set(), new Set()], body = held(parts, "face"), { children = [] } = standing({ tone: "metal" }, () => body.build());
    const find = ({ port, children }: Data) => {
      if (port) own[port.input ? 0 : 1].add(port.name);
      children?.forEach(find);
    };
    children.forEach(find);
    for (const { output } of card.data.anchors ?? []) if (output !== undefined) ends.set("output:" + output, null);
    currentCard().sizeOutputs?.();
    const { hidden } = currentCard();
    const sides = [[...Object.keys(inputs), ...groups], [...outputs, ...gone]].map((names, side) => names.filter(name => !own[side].has(name) && hidden[side].get(name) !== false && (side || !vacant.includes(name) || ends.has("input:" + name))));
    const pocket = children.some(child => child.mount?.mode === "slot");
    if (pocket) {
      const [left, right] = sides.map(names => length(15 - GAP - (names.length ? RAIL : BARE)));
      for (const child of children) {
        if (child.mount?.mode !== "slot") continue;
        child.style = addStyle(child.style ?? {}, { margin: { left, right, top: "10px" } });
      }
    }
    const key = JSON.stringify([pocket, sides[0].map(name => [name, inputs[name]]), sides[1], ...hidden.map(side => [...side.keys()])]), shell = shells.get(key) ?? cased(sides, pocket);
    card.data.style = card.data.style ? addStyle({ ...shell.look }, card.data.style) : shell.look;
    shells.set(key, card.shell = shell);
    body.built = { ...shell.body, children: [...children, ...grips(children)] };
    card.items = [...shell.before, body, ...shell.after, ...card.items];
  }

  const standard = () => plate(...[...currentCard().args, ...unseen()].map(name => parts.field(name)), ...currentCard().outputs.filter(name => !Object.hasOwn(currentCard().inputs, name)).map(name => parts.field(">" + name)));

  function refresh(data: Data): Card["refresh"] {
    const gauge = seats.get(data)?.gauge;
    if (gauge && data.children?.length === 1) {
      const { key, output, paint } = gauge;
      return (previous, read, changes) => {
        const child = previous.children![0], next = paint(child, read(key, output));
        const value = next.text ?? next.canvas?.commands.at(-1)?.d;
        if (typeof value === "string" && child.style === next.style && child.children === next.children) changes.values?.push(value);
        else changes.values = undefined;
        return child === next ? previous : { ...previous, children: [next] };
      };
    }
    if (!data.holds || !data.children?.length) return;
    const updates = data.children.map(refresh);
    if (updates.some(update => !update)) return;
    return (previous, read, changes) => {
      const children = previous.children!;
      let next: Data[] | undefined;
      for (let i = 0; i < children.length; i++) {
        const child = updates[i]!(children[i], read, changes);
        if (child !== children[i]) (next ??= children.slice())[i] = child;
      }
      return next ? { ...previous, children: next } : previous;
    };
  }

  function whole(face: unknown) {
    if (!isElement(face)) return null;
    if (face.paint) {
      const size = face.data.style?.size as Style | undefined, { w, h } = face.paint;
      if (w !== undefined && size?.width === "100%") face.width(w);
      if (h !== undefined && size?.height === "100%") face.height(h);
    }
    const root = standing({}, () => face.build()), { children = [] } = root, at = children.findIndex(child => child.holds === "face"), body = children[at], { shell } = face;
    if (!shell || !body) {
      currentCard().sizeOutputs?.();
      const missing = grips([root]);
      return { root: missing.length ? { children: [root, ...missing] } : root };
    }
    const untouched = root.style === shell.look && Object.keys(root).length === 2 && children.length === shell.before.length + 1 + shell.after.length;
    if (untouched && current().motion && !current().motion?.moving) currentCard().refresh = refresh(body);
    const cut = (): Data => ({ ...root, children: children.with(at, shell.body) });
    return { root: untouched ? shell.root ??= currentCard().still(cut()) : cut(), face: body };
  }

  return {
    whole, standard,
    kit: Object.freeze({
      ...parts, plate, ring, icon,
      canvas: (width, height, paint) => painted(width, height, paint),
      piano: (width, held) => pianoKeys(width, held),
      title: () => headed([], 0),
      row: (...parts) => held(parts, "row"),
      column: (...parts) => held(parts, "column"),
      moved: (from, pixels, unit, limits) => hand({ ...current().hand, from: { x: 0, y: 0 }, dx: 0, dy: 0 }).moved(from, pixels, unit, limits),
      travel: (name, target, ms) => instruments.travel(name, target, ms),
      steady: (value, fits = () => true) => currentCard().context.keep(value, fits),
      words: (value, unit) => inWords(value, unit),
      roundUp: number => gp.roundUp(number),
    } satisfies Kit),
  };
})();
function onPaper(part: Data): Data {
  const { canvas, children, style } = part, ink = "#143452";
  const strip = (look: Style): Style => {
    const result = { ...look };
    delete result.box_shadow;
    if (result.text) result.text = { ...result.text as Style, color: ink };
    if (result.bg) result.bg = "#15335414";
    return result;
  };
  const flat = (command: Command): Command => {
    const next = { ...command };
    delete next.shadow;
    if (command.op === "text") next.color = ink;
    if (typeof command.fill === "object") next.fill = "#eadcbf";
    if (typeof command.stroke === "object") next.stroke = "#ad9473";
    return next;
  };
  return { ...part, ...style && { style: strip(style) }, ...canvas && { canvas: { ...canvas, commands: canvas.commands.map(flat) } }, ...children && { children: children.map(onPaper) } };
}
const indexed = new WeakMap<Data, ReturnType<typeof controlsIn>>();
function controlsIn(face: Data) {
  const { hands } = currentCard(), keys = new Map<string, Button>(), controls: { data: Data; key?: string }[] = [];
  function visit(data: Data): { alone: boolean; input?: string; binding?: string } {
    const { id, port, anchors, style, children = [] } = data, button = buttons.get(data), seat = seats.get(data);
    if (button && !keys.has(button.port)) keys.set(button.port, button);
    const at = controls.length, alone = id !== undefined || !!seat;
    let input = anchors?.find(a => a.input !== undefined)?.input ?? (port?.input ? port.name : undefined);
    let nested = false, active = false, binding: string | undefined;
    for (const act of [data.press, data.rightPress, data.drag, data.edit, data.words] as (Partial<Act> | undefined)[]) if (act) {
      active = true;
      const set = act.binding ?? (act.data as Partial<Act> | undefined)?.binding, sets = hands.get(act.action ?? set ?? act.name ?? "");
      binding ??= sets ? Object.keys(sets)[0] : set;
    }
    for (const child of children) {
      const found = visit(child);
      nested ||= found.alone;
      input ??= found.input;
      binding ??= found.binding;
    }
    const boxed = !nested && !data.holds && style && ["bg", "box_shadow", "border_widths"].some(look => look in style);
    if (port || data.shows) controls.length = at;
    else if (alone || data.text !== undefined || data.canvas || data.image || active || boxed) {
      controls.length = at;
      controls.push({ data, key: id ?? seat?.part ?? input ?? binding });
    }
    return { alone: alone || nested, input, binding };
  }
  visit(face);
  const found = new Map<string, Data>();
  for (const { data, key } of controls) if (key !== undefined && (!found.has(key) || data.id !== undefined && found.get(key)?.id === undefined)) found.set(key, data);
  const index = { keys, found };
  indexed.set(face, index);
  return index;
}
function lineIn(card: { readonly root: Data; readonly face?: Data }, port: string): Surface {
  const now = currentCard(), face = card.face ?? card.root;
  const { keys, found } = indexed.get(face) ?? controlsIn(face), button = keys.get(port), first = button ? undefined : found.get(port), seat = first && seats.get(first);
  const built = ({ make }: Pick<NonNullable<Element["seat"]>, "make">): Surface => {
    const { width, height, root } = make(fieldSize.width, fieldSize.height, "none");
    const data = onPaper(root instanceof Element ? root.build(width, height, 1, "=" + port) : root);
    if (data.edit || data.text !== undefined) {
      const ruler = data.children?.some(child => child.drag?.type === "slide");
      if (!ruler) delete data.canvas;
    }
    const shown = now.value(port);
    if (screenOf(shown)) {
      const picture = painted(width, height, p => p.show(shown, 3, 3, width - 6, height - 6));
      return { width, height, root: { ...data, ...picture.build(width, height, 1, "=" + port) } };
    }
    return { width, height, root: data };
  };
  return built(button ?? (seat?.lines ? seat : lineOf(port)));
}
function inkTrace(port: string, value: number) {
  const frame = current().motion;
  if (!frame || frame.still) return;
  const tracks = frame.tracks ??= new Map(), key = "ink:" + port;
  const trace = tracks.get(key) as InkTrace | undefined ?? { values: [] };
  const { values } = trace, last = values.at(-1);
  if (!last || frame.now - last.at >= 1000 / 36) {
    values.push({ at: frame.now, y: value });
    while (values[0].at < frame.now - 4000) values.shift();
    tracks.set(key, trace);
  }
  const samples = values.map(p => p.y), low = Math.min(...samples), span = Math.max(...samples) - low;
  if (span > 0 && values.length > 2) {
    const start = values[0].at, duration = values[values.length - 1].at - start;
    const points = values.map(p => ({ x: (p.at - start) / duration, y: (p.y - low) / span }));
    if (points.length >= 60) return points;
    const slope = (i: number) => (points[i + 1].y - points[i].y) / (points[i + 1].x - points[i].x);
    const tangent = points.map((_, i) => {
      if (!i) return slope(0);
      if (i === points.length - 1) return slope(i - 1);
      const a = slope(i - 1), b = slope(i);
      return a * b > 0 ? 2 * a * b / (a + b) : 0;
    });
    return points.flatMap((p, i) => {
      if (!i) return [p];
      const prev = points[i - 1], w = p.x - prev.x, n = Math.ceil(68 * w);
      return Array.from({ length: n }, (_, j) => {
        const t = (j + 1) / n, u = 1 - t;
        const y = prev.y + (p.y - prev.y) * t * t * (3 - 2 * t) + w * t * u * (u * tangent[i - 1] - t * tangent[i]);
        return { x: prev.x + w * t, y };
      });
    });
  }
}
function printed(port: string, value: unknown): Surface & { readonly plain: true; readonly trace?: readonly Vector2[] } | null {
  const own = currentCard().kind(port, true), sound = screenOf(value) === "sound" ? value as Sound : undefined;
  const shown = value, shape = own;
  const list = Array.isArray(shown);
  const native = shown instanceof Date || shown instanceof Set || shown instanceof Map || ArrayBuffer.isView(shown);
  if (!sound && !list && !native && !isNumber(shown) && typeof shown !== "boolean" && !(typeof shown === "string" && shown.trim()) && !isColored(shown, shape)) return null;
  const bars = list && !isColored(shown, shape) && shown.length > 4 && shown.slice(0, 20).every(isNumber) ? shown.slice(0, 20) as number[] : undefined;
  const ink = "#172237", trace = isNumber(shown) && inkTrace(port, shown);
  const width = trace ? 182 : isColored(shown, shape) || typeof shown === "boolean" ? 54 : isNumber(shown) ? 120 : 188, height = sound || trace || bars ? 48 : 34, size = trace ? 22 : 26, { unit } = members(own).find(({ type }) => type === "number") ?? {}, format = formatFor(unit), look = { key: "=" + port, y: height / 2, x: trace ? 95 : 0, width: trace ? width - 95 : width, size, color: ink };
  const words = list && !isColored(shown, shape) ? instruments.caption(shown, { letters: 48, digits: 5, shape }) : shown;
  const long = typeof shown === "string" && 16 * instruments.measure(shown) > width;
  const face = long ? painted(width, height, p => p.show(shown, 0, 0, width, height, { size: 13, align: "end", color: ink })) : instruments.face(width, height, p => {
    if (trace) {
      const points = trace.map(({ x, y }) => `${gp.round(3 + 84 * x)} ${gp.round(42 - y * 36)}`);
      p.path("M" + points.join("L"), ink, 3);
      p.draw.circle(87, 42 - trace[trace.length - 1].y * 36, 4.5, { fill: ink });
    }
    if (bars) {
      const bottom = Math.min(...bars, 0), range = Math.max(...bars, 0) - bottom || 1, step = width / bars.length;
      const y = (v: number) => 43 - 38 * (v - bottom) / range;
      bars.forEach((v, i) => {
        const x = step * (i + 0.5);
        p.draw.rect(x - step * 0.28, Math.min(y(v), y(0)), step * 0.56, Math.abs(y(v) - y(0)), { fill: ink });
        p.draw.circle(x, y(v), 3, { fill: "#df4924" });
      });
    } else if (sound) p.wave(sound, 0, height / 2, width, height, ink, undefined, true);
    else if (typeof shown === "boolean") p.draw.circle(width / 2, height / 2, 11, { stroke: ink, strokeWidth: 2, ...shown && { fill: ink } });
    else if (isNumber(shown)) p.number(shown, { ...look, align: trace ? "end" : "middle", ...given({ unit: format ? undefined : unit, format }) });
    else if (isColored(shown, shape)) p.draw.circle(width / 2, height / 2, 15, { fill: gp.hex(shown), stroke: "#fff5de", strokeWidth: 2 });
    else p.value(words, { ...look, x: 0, height, ...given({ shape }) });
  }) as Element;
  const root = face.size(width, height).build(undefined, undefined, 1, "=" + port);
  return { width, height, plain: true, root, ...trace && { trace: trace.map(({ x, y }): Vector2 => [x, y]) } };
}
function showing(port: string, value: unknown): Surface & { readonly plain?: boolean } | null {
  const sort = screenOf(value), sheet = { width: 270, height: 180 };
  if (!sort || sort === "sound") return printed(port, value);
  const drawing = sort === "drawing" ? media().sketch(value) : null, picture = sort === "mesh" ? media().model(value as Mesh) : value as Picture;
  if (drawing && !(drawing.width > 0 || drawing.height > 0)) return null;
  const [width, height] = gp.fit(drawing ?? picture ?? sheet, sheet).box.slice(2).map(n => Math.max(1, Math.ceil(n)));
  if (sort === "texture" && picture) {
    const [x, y, w, h] = gp.fit(picture, { width, height }).box;
    if (media().mediaError(picture, pictureRoom(w, h, x, y))) return null;
  }
  const face = painted(width, height, p => {
    p.show(value, 0, 0, width, height);
  });
  return { width, height, root: face.build(undefined, undefined, 1, ">") };
}
function wish(width: number, height: number, face: () => Box, waits: boolean) {
  currentCard().wish = { port: waits ? "?" : "~", make: () => ({ width, height, root: (face() as Element).build(width, height, 1, "?") }) };
}
