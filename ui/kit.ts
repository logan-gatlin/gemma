const GAP = 7;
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
  box.items.forEach(put);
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
  const { inputs, groups, vacant, stray, group, shown } = currentCard();
  const open = (name: string) => !shown.has(name) && !vacant.includes(name) && !stray.includes(name) && !onlyNamed(name);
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
  function cased(sides: readonly (readonly string[])[]): Shell {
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
      groove().left(rails[0]), groove().right(rails[1]),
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
    const sides = [[...Object.keys(inputs), ...groups], [...outputs, ...gone]].map((names, side) => names.filter(name => !own[side].has(name) && (side || !vacant.includes(name) || ends.has("input:" + name))));
    const key = JSON.stringify([sides[0].map(name => [name, inputs[name]]), sides[1]]), shell = shells.get(key) ?? cased(sides);
    card.data.style = card.data.style ? addStyle({ ...shell.look }, card.data.style) : shell.look;
    shells.set(key, card.shell = shell);
    body.built = { ...shell.body, children };
    card.items = [...shell.before, body, ...shell.after, ...card.items];
  }

  const standard = () => plate(...[...currentCard().settings, ...unseen()].map(name => parts.field(name)), ...currentCard().outputs.filter(name => !currentCard().known(name)).map(name => parts.field(">" + name)));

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
    if (!shell || !body) return { root };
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
interface Many { readonly value: unknown; readonly kind: Kind }
function lineIn(card: { readonly root: Data; readonly face?: Data }, port: string, many: () => Many | undefined): Surface {
  const now = currentCard(), { hands, value, kind } = now;
  const all = (data: Data): Data[] => [data, ...(data.children ?? []).flatMap(all)];
  const actsOf = ({ press, rightPress, drag, edit, words }: Data) => [press, rightPress, drag, edit, words].filter(act => act !== undefined) as Partial<Act>[];
  const settingsOf = ({ action, binding, name = "", data }: Partial<Act>) => {
    const set = binding ?? (data as Partial<Act> | undefined)?.binding, sets = hands.get(action ?? set ?? name);
    return sets ? Object.keys(sets) : set === undefined ? [] : [set];
  };
  function keyOf(data: Data) {
    const parts = all(data), inputs = parts.flatMap(({ anchors = [], port }) => [...anchors.map(({ input }) => input), port?.input ? port.name : undefined]);
    return seats.get(data)?.part ?? inputs.find(input => input !== undefined) ?? parts.flatMap(actsOf).flatMap(settingsOf)[0];
  }
  const alone = (data: Data) => data.id !== undefined || seats.has(data);
  const boxed = ({ style = {}, holds }: Data) => !holds && ["bg", "box_shadow", "border_widths"].some(look => look in style);
  function controls(data: Data): Data[] {
    const { text, canvas, image, shows, children = [] } = data;
    if (data.port || shows) return [];
    const whole = alone(data) || text !== undefined || canvas || image || actsOf(data).length || boxed(data) && !children.flatMap(all).some(alone);
    return whole ? [data] : children.flatMap(controls);
  }
  const face = card.face ?? card.root, button = all(face).map(data => buttons.get(data)).find(button => button?.port === port);
  const found = controls(face), first = found.find(({ id }) => id === port) ?? found.find(data => data.id === undefined && keyOf(data) === port), seat = first && seats.get(first);
  const built = ({ make }: Pick<NonNullable<Element["seat"]>, "make">): Surface => {
    const { width, height, root } = make(fieldSize.width, fieldSize.height, "none");
    return { width, height, root: root instanceof Element ? root.build(width, height, 1, "=" + port) : root };
  };
  const whole = button || !now.wired(port) || screenOf(value(port)) ? undefined : many();
  if (!whole) return built(button ?? (seat?.lines ? seat : lineOf(port)));
  Object.assign(now, { value: () => whole.value, kind: () => whole.kind });
  try {
    return built(lineOf(port));
  } finally {
    Object.assign(now, { value, kind });
  }
}
function printed(port: string, value: unknown, many: () => Many | undefined): Surface & { readonly plain: true } | null {
  const own = currentCard().kind(port, true), sound = screenOf(value) === "sound" ? value as Sound : undefined;
  const whole = sound || value && typeof value === "object" && screenOf(value) ? undefined : many(), shown = whole ? whole.value : value, shape = whole?.kind ?? own;
  const list = Array.isArray(shown) && shown.length < 13 && shown.every(item => typeof item !== "object") && shown.some(item => item !== undefined);
  if (!sound && !list && !isNumber(shown) && typeof shown !== "boolean" && !(typeof shown === "string" && shown.trim()) && !isColored(shown, shape)) return null;
  const width = 188, height = sound ? 48 : 34, size = 26, { unit } = members(own).find(({ type }) => type === "number") ?? {}, format = formatFor(unit), look = { key: "=" + port, y: height / 2, width, size };
  const words = list && !isColored(shown, shape) ? instruments.caption(shown, { letters: 48, digits: 5, shape }) : shown;
  const long = typeof shown === "string" && 16 * instruments.measure(shown) > width;
  const face = long ? painted(width, height, p => p.show(shown, 0, 0, width, height, { size: 13, align: "end", color: instruments.mint })) : instruments.face(width, height, p => {
    if (sound) p.wave(sound, 0, height / 2, width, height, instruments.mint, undefined, true);
    else if (typeof shown === "boolean") p.lamp(shown, width - 14, height / 2, 11);
    else if (isNumber(shown)) p.number(shown, { ...look, ...given({ unit: format ? undefined : unit, format }) });
    else p.value(words, { ...look, x: 0, height, ...given({ shape }) });
  }) as Element;
  return { width, height, plain: true, root: face.size(width, height).build(undefined, undefined, 1, "=" + port) };
}
function showing(port: string, value: unknown, many: () => Many | undefined): Surface & { readonly plain?: boolean } | null {
  const sort = screenOf(value), sheet = { width: 270, height: 180 }, fault = sort === "texture" && media().mediaError(value as Picture);
  if (!sort || sort === "sound") return printed(port, value, many);
  if (fault) return null;
  const drawing = sort === "drawing" ? media().sketch(value) : null, picture = sort === "mesh" ? media().model(value as Mesh) : value as Picture;
  if (drawing && !(drawing.width > 0 || drawing.height > 0)) return null;
  const [width, height] = (drawing || !picture ? [sheet.width, sheet.height] : gp.fit(picture, sheet).box.slice(2)).map(Math.ceil), rim = drawing ? 12 : 0;
  const tone = drawing && instruments.travel("tone", stays("tone", drawing.lightness(), 0.64, 0.72) ? 1 : 0);
  const face = painted(width, height, p => {
    if (tone !== null) p.rect(0, 0, width, height, gp.blend("#f3eddb", "#53696f", tone));
    p.show(value, rim, rim, width - 2 * rim, height - 2 * rim);
  });
  if (sort !== "mesh") face.style({ box_shadow: [{ color: "#030a14a0", offset: { x: 0, y: 4 }, blur_radius: 12, spread_radius: 0, inset: false }] });
  return { width, height, root: face.build(undefined, undefined, 1, ">") };
}
function wish(width: number, height: number, face: () => Box, waits: boolean) {
  currentCard().wish = { port: waits ? "?" : "~", make: () => ({ width, height, root: (face() as Element).build(width, height, 1, "?") }) };
}
