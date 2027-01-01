const { painted, inWords, isColored } = (() => {
  const { linear } = gp, { min, max } = Math, { ivory, ink, legend, mint, amber, red, low, dim, axisInk, axisGlow } = instruments;
  const paper = { bright: ink, quiet: legend, faint: "#aca892", hand: "#b04e00", cable: "#0c7468", fault: "#b3261e", x: axisInk[0], y: axisInk[1], z: axisInk[2] };
  const tones: Record<Ground, Table<string>> = {
    glass: { bright: ivory, quiet: low, faint: dim, hand: amber, cable: mint, fault: red, x: axisGlow[0], y: axisGlow[1], z: axisGlow[2] },
    paper, metal: { ...paper, faint: "#8a9295" },
    idle: Object.fromEntries(Object.keys(paper).map(name => [name, paper.faint])),
  };
  type Metal = "steel" | "brass";
  const sides: Table<Ground> = { glass: "glass", hole: "glass", handle: "glass", paper: "paper", key: "paper", down: "paper", idle: "idle", steel: "metal", brass: "metal", screw: "metal", knob: "metal", wheel: "metal" };
  const isMetal = (fill: unknown): fill is Metal => fill === "steel" || fill === "brass";
  const isTint = (look: PenLook | Tint): look is Tint => typeof look === "string" || Array.isArray(look);
  const pairs = <T, U>(value: T | null | undefined, use: (value: T) => U) => value === null || value === undefined ? undefined : use(value);
  const formatOf = ({ unit, format = formatFor(unit) }: Pick<Limits, "unit" | "format"> = {}) =>
    ({ format, ...format !== "percentage" && format !== "duration" && { unit } });
  const flats: Table<[Paint, string]> = {
    glass: [linear("#101c20", "#1b3031"), "#0c1517"], paper: ["#fffdf3", "#8b9290"], hole: ["#0e1416", "#5e686b"], handle: [linear("#626d72", "#1a2023"), "#0f1416"],
    key: [linear("#fffef8", "#deded7"), "#828481"], down: [linear("#c4c3bc", "#deded7"), "#828481"],
    ...Object.fromEntries(Object.entries(metals).map(([name, { light, dark, edge }]) => [name, [linear(light, dark), edge]])),
  };
  const caps = kept<string, { readonly frame: Style; readonly face: Data }>(512);
  const wheels = kept<number, { readonly size: Dial; readonly bare: Element }>(32);
  function rainbow(side: number, onDrag: PenLook["onDrag"]) {
    const wheel = wheels(side, () => {
      const size = { side, rim: side * 16 / 188, disc: side * 156 / 188 };
      return { size, bare: colors.dial(null, {}, size) };
    });
    if (!onDrag) return wheel.bare;
    const { kind, value } = currentCard(), keys = controlsOf(onDrag);
    const channel = (unit: string) => keys.find(key => members(kind(key)).some(k => k.type === "number" && k.unit === unit));
    const angle = channel("°"), strength = channel("%");
    const both = angle && strength, [turn, reach] = (both ? [[angle], [strength]] : [keys, keys]).map(names => 1 - instruments.loose(names));
    if (!turn && !reach) return wheel.bare;
    if (!both) return colors.dial(null, { whole: turn }, wheel.size, false);
    const hue = value(angle), saturation = value(strength), whole = turn * reach, known = isNumber(hue) && isNumber(saturation);
    return colors.dial(known ? { hue: hue / 360, saturation, value: 1 } : null, { hue: turn - whole, saturation: reach - whole, whole }, wheel.size, false);
  }
  const isColored = (value: unknown, kind?: Kind): value is Color => Array.isArray(value) && value.length === 4 && value.every(Number.isFinite)
    && (kind ? members(kind).some(({ name }) => name === "color") : value.every(part => part >= 0 && part <= 1));

  function penOf(p: Tools): Pen & { finish(): void } {
    const draw = p.draw as Drawing, size = { width: p.width, height: p.height }, area = { size: [p.width, p.height] as const }, under = ground.tone ?? "metal", inked = !!ground.inked;
    let hits: Element[] = [], turn = 0;
    const laid: { readonly box: Vector4; readonly tone: Ground }[] = [];
    const over = (x: number, y: number) => laid.findLast(({ box: [left, top, width, height] }) => x >= left && x <= left + width && y >= top && y <= top + height)?.tone;
    function ink(tint: string | Color, x: number, y: number): string;
    function ink(tint: Tint, x: number, y: number): string | Exclude<Paint, string>;
    function ink(tint: Tint, x: number, y: number) {
      if (typeof tint === "string") {
        if (/^#([0-9a-f]{3,4}|[0-9a-f]{6}|[0-9a-f]{8})$/i.test(tint)) return tint.length > 5 ? tint : "#" + [...tint.slice(1)].map(digit => digit + digit).join("");
        const tone = tones[over(x, y) ?? under];
        return Object.hasOwn(tone, tint) ? tone[tint] : misfit(tint);
      }
      if (typeof tint[0] === "number") return gp.hex(tint as Color);
      const [from, to, angle] = tint as readonly [string, string, number?];
      return linear(ink(from, x, y), ink(to, x, y), angle);
    }
    function misfit(word: string): never {
      throw Error(`There is no color "${word}"`);
    }
    const plain = (paint: Paint) => typeof paint === "string" ? paint : (paint as { readonly from: string }).from;

    function flush() {
      if (!draw.commands.length && !hits.length) return;
      draw.layers.push(draw.commands, ...hits);
      draw.commands = [], hits = [];
    }
    function put(element: Element, part = "~") {
      flush();
      element.slot = part + turn;
      draw.layers.push(element);
    }
    function apart(paint: () => void, clip?: Numbers) {
      const { commands, layers } = draw, before = hits, own = turn;
      draw.commands = [], draw.layers = [], hits = [];
      try {
        paint();
        flush();
        return gp.div().absolute().left(0).top(0).size(size.width, size.height).children(layered(draw.layers, size, clip));
      } finally {
        draw.commands = commands, draw.layers = layers, hits = before, turn = own;
      }
    }
    const placed = <B extends Box>(element: B, [x, y, width, height]: Vector4) => element.absolute().left(x).top(y).size(width, height);
    function seen(opacity: number | undefined, paint: () => void) {
      if (opacity === undefined || opacity >= 1) paint();
      else if (opacity > 0) put(apart(paint).opacity(opacity));
    }

    const locked = ({ onPress, onDrag, onRightPress }: PenLook) => {
      const names = [onPress, onDrag, onRightPress].flatMap(controlsOf);
      return names.length > 0 && names.every(currentCard().wired);
    };
    const cabled = ({ onPress, onDrag }: PenLook) => 1 - instruments.loose(controlsOf(onDrag || onPress));
    const handed = ({ onPress, onDrag, onRightPress }: PenLook) => onPress !== undefined || !!(onDrag || onRightPress);
    function answering(element: Element, { onPress, onDrag, onRightPress, cursor, id }: PenLook, place: Area) {
      element.area = place;
      element.slot = "." + turn;
      if (onPress !== undefined) element.onPress(onPress);
      if (onDrag) element.onDrag(onDrag);
      if (onRightPress) element.onRightPress(onRightPress);
      if (cursor) element.cursor(cursor);
      return id === undefined ? element : element.id(id);
    }

    const spanOf = (look: PenLook) => [look.min ?? look.span?.[0], look.max ?? look.span?.[1]] as const;
    interface Form { readonly box: Vector4; readonly value?: unknown; readonly radius?: number; readonly round?: boolean }
    function tonesOf(color: string): Tone {
      const face = sideOf(color) === "glass" ? "#ffffff" : host.ink;
      return [gp.blend(color, "#ffffff", 0.3), color, gp.blend(color, "#ffffff", 0.6), gp.blend(color, "#000000", 0.45), face];
    }
    const toneOf = ({ fill, color, onPress }: PenLook, [x, y]: Vector4) => {
      if ((fill === "key" || fill === "down") && onPress === false) return "idle";
      const word = typeof fill === "string" && Object.hasOwn(sides, fill) ? fill : undefined, tint = word ? color : fill;
      return (word === "key" || word === "down" || word === "handle" || !word) && tint ? sideOf(ink(tint, x, y)) ?? pairs(word, word => sides[word]) : pairs(word, word => sides[word]);
    };
    function lay({ box, radius, round, value }: Form, look: PenLook, depth?: number) {
      const [x, y, width, height] = box, { fill, stroke, width: weight = 1, lift, glow, color } = look, draws = { draw, inset: (by: number, fill: Paint, more?: object) =>
        draw.rect(x + by, y + by, width - 2 * by, height - 2 * by, { radius: max(0, corner - by), fill, ...more }) };
      const [mx, my] = [x + width / 2, y + height / 2], word = typeof fill === "string" && Object.hasOwn(sides, fill) ? fill : undefined;
      const corner = round ? width / 2 : radius ?? (word === "glass" ? corners.display : word ? corners.control : 0), { inset } = draws;
      const shadow = [glow ? { blur: glow, color: plain(ink(!word && fill ? fill : color ?? "hand", mx, my)) } : null, lift ? { y: lift, blur: 1.2 * lift, color: "#0b10137c" } : null].filter(shade => !!shade);
      const paint = fill && !word ? ink(fill, mx, my) : undefined;
      for (const shade of shadow) draw.rect(x, y, width, height, { radius: corner, fill: paint ?? "#1b2123", shadow: shade });
      if (word === "glass") {
        if (!round) p.well(...box, corner);
        else inset(0, linear("#676d6e", "#ffffff")), inset(1, linear("#090f10", "#323c3d")), inset(3, linear("#101c20", "#1b3031"), { stroke: "#0c1517" });
      } else if (word === "paper") {
        if (!round) p.slip(...box, corner);
        else inset(0, linear("#59656a", "#ffffff")), inset(1, "#fffdf3");
      } else if (word === "hole") p.opening(...box, { radius: corner });
      else if (isMetal(word)) {
        const { edge, dark, mid, light } = metals[word];
        if (round) p.disc(mx, my, corner, word, { shadow: false });
        else inset(0, edge), inset(0.8, linear(light, dark)), inset(2, linear(gp.blend(light, mid, 0.4), mid));
      } else if (word === "screw") p.screw(mx, my, min(width, height) / 2);
      else if (word === "handle") {
        p.handle(...box, corner, color && ink(color as string, mx, my));
      } else if (word === "key" || word === "down") {
        const tone = locked(look) ? keyTones.locked : color ? tonesOf(plain(ink(color, mx, my))) : keyTones.white;
        draw.rect(x, y, width, height, { radius: corner, fill: bed });
        const sunk = depth ?? keyDepth(x, y, word);
        cap(draw, [x, y + sunk, width, height - sunk], corner, tone, word === "down");
      } else if (word === "knob") {
        const share = cabled(look), rest = [value, spanOf(look), mx, my, min(width, height)] as const;
        seen(1 - share, () => turning(p, ...rest));
        seen(share, () => meter(p, ...rest));
      } else if (word === "wheel") {
        const side = min(width, height);
        put(placed(gp.div().child(rainbow(side, look.onDrag)), [mx - side / 2, my - side / 2, side, side]) as Element, "=");
      }
      else if (paint && !shadow.length) draw.rect(x, y, width, height, { radius: corner, fill: paint });
      if (!stroke) return;
      const half = weight / 2, line = round ? gp.oval([mx, my], corner - half) : frame(x + half, y + half, width - weight, height - weight, max(0, corner - half));
      if (isMetal(stroke)) return p.wire(line, weight, stroke);
      const edge = ink(stroke, mx, my);
      if (typeof edge === "string") draw.rect(x, y, width, height, { radius: corner, stroke: edge, strokeWidth: weight });
      else draw.path(line, { stroke: edge, strokeWidth: weight });
    }
    const frame = (x: number, y: number, width: number, height: number, r: number) => {
      const bend = (across: number, down: number) => `a${r} ${r} 0 0 1 ${across} ${down}`;
      return `M${x + r} ${y}h${width - 2 * r}${bend(r, r)}v${height - 2 * r}${bend(-r, r)}h${2 * r - width}${bend(-r, -r)}v${2 * r - height}${bend(r, -r)}Z`;
    };

    const keyDepth = (x: number, y: number, word: "key" | "down") => instruments.travel(`key:${x},${y}`, word === "down" ? sink : 0, word === "down" ? 85 : 215);
    function shape(form: Form, look: PenLook, inside?: () => void, type?: number, align?: PenLook["align"]) {
      const { box, round } = form, [x, y, width, height] = box, corner = round ? width / 2 : form.radius ?? 0, tone = toneOf(look, box);
      const contents = () => {
        if (tone) laid.push({ box, tone });
        if (!inside) return;
        const clip = apart(inside, [x, y, width, height, corner]);
        put(placed(gp.div(), box).overflowHidden().child(clip.left(-x).top(-y)));
      };
      if ((look.fill === "key" || look.fill === "down") && look.onPress && !locked(look)) {
        const rim = round ? width / 2 : form.radius ?? corners.control, depth = keyDepth(x, y, look.fill);
        const simple = inside && typeof form.value === "string" && !look.color && !look.stroke && !look.lift && !look.glow && Number.isFinite(type);
        const key = simple ? JSON.stringify([box, size, corner, rim, look.fill, depth, form.value, type, align, look.font, under, inked, look.opacity ?? 1]) : undefined;
        const at = { ...area, at: [x, y] as Vector2 };
        const make = () => {
          const whole = apart(() => {
            lay(form, look, depth);
            contents();
          }).left(-x).top(-y);
          const frame = placed(gp.div(), box).rounded(rim).bg(bed).overflowHidden().opacity(look.opacity ?? 1);
          return { frame, whole, face: gp.div().absolute().left(0).right(0).top(0).bottom(0).hover(look => look.opacity(0.93)).active(look => look.top(sink).bottom(-sink)) };
        };
        if (!key) {
          const { frame, whole, face } = make();
          return put(frame.child(answering(face.child(whole), look, at)), ".");
        }
        const cap = caps(key, () => {
          const { frame, whole, face: { data: { style, hover, active } } } = make(), { still } = currentCard();
          return { frame: still(frame.data.style!), face: { style: still(style!), hover: still(hover!), active: still(active!), children: still([whole.build(undefined, undefined, 0, "")]) } };
        });
        if (tone) laid.push({ box, tone });
        return put(new Element({ style: cap.frame }).child(answering(new Element({ ...cap.face }), look, at)), ".");
      }
      const share = look.fill === "handle" ? cabled(look) : 0;
      seen(look.opacity, () => {
        seen(1 - share, () => {
          lay(form, look);
          contents();
        });
        seen(share, () => p.mark(...box));
      });
      if (!handed(look)) return;
      const radius = look.hitRadius ?? (round ? width / 2 : undefined), rim = round ? width / 2 : form.radius ?? corners.control;
      const hit = radius === undefined ? placed(gp.div(), box).rounded(look.fill === "handle" ? rim : corner) as Element : new Element().absolute().rounded(radius);
      if (look.fill === "handle" && share < 1) {
        const glow = gp.fade(amber, 0.25);
        if (look.hitRadius) hit.opacity(0).hover(look => look.opacity(1)).child(gp.div().absolute()
          .left(look.hitRadius - width / 2).top(look.hitRadius - height / 2).size(width, height).rounded(rim).bg(glow));
        else hit.hover(look => look.bg(glow));
      }
      if (look.fill === "knob" && look.onDrag) hit.data.turn = bearing(form.value, spanOf(look));
      hits.push(answering(hit, look, radius === undefined ? { ...area, at: [x, y] } : { ...area, d: gp.oval([x + width / 2, y + height / 2], radius), filled: true }));
    }

    function way(way: string | readonly Vector2[], look: PenLook) {
      const points = typeof way === "string" ? null : way, d = points ? gp.trail(points) : way as string, [x, y] = points?.[0] ?? (/^\s*M\s*(-?[\d.e+-]+)[\s,]*(-?[\d.e+-]+)/i.exec(d)?.slice(1).map(Number) as Vector2 | undefined) ?? [0, 0];
      if (points && points.length < 2) return;
      const { fill, stroke, width = 1, opacity, lift, glow } = look;
      const flat = typeof fill === "string" && Object.hasOwn(flats, fill) ? flats[fill] : undefined, paint = flat?.[0] ?? pairs(fill, fill => ink(fill, x, y)), line = isMetal(stroke) ? undefined : pairs(stroke, stroke => ink(stroke, x, y));
      const share = fill === "handle" ? cabled(look) : 0;
      if (lift) seen(1 - share, () => put(apart(() => draw.path(d, { ...paint && { fill: "#0b1013" }, ...stroke && { stroke: "#0b1013", strokeWidth: width, round: true } })).top(lift).opacity(0.4)));
      seen(opacity, () => {
        if (glow) for (const share of [1, 0.5]) draw.path(d, { stroke: gp.fade(plain(line ?? paint ?? ink("hand", x, y)).slice(0, 7), 0.16), strokeWidth: (stroke ? width : 0) + glow * share, round: true });
        seen(1 - share, () => {
          if (paint) draw.path(d, { fill: paint, ...flat && { stroke: flat[1], strokeWidth: 0.8 } });
          if (isMetal(stroke)) {
            if (points?.length === 2) p.rod(...points[0], ...points[1], width, stroke);
            else p.wire(d, width, stroke);
          } else if (line) draw.path(d, { stroke: line, strokeWidth: width, round: true });
        });
        seen(share, () => look.hitCenter ? p.mark(...look.hitCenter, 0, 0) : p.trace(d));
      });
      if (handed(look)) hits.push(answering(new Element().absolute(), look, look.hitCenter && look.hitRadius
        ? { ...area, d: gp.oval(look.hitCenter, look.hitRadius), filled: true }
        : { ...area, d, filled: !!fill, reach: stroke ? max(5, width / 2) : 0 }));
    }

    const spread = (align: PenLook["align"] = "center") => ({ start: 0, center: 0.5, end: 1 })[align];
    const paneAlign = (align: PenLook["align"] = "center"): Align => align === "center" ? "middle" : align;
    function write(text: string, [x, y, width, height]: Vector4, { color, size: type = 14, align, font }: PenLook) {
      const at = x + width * spread(align), middle = y + height / 2, tone = over(at, middle), line = Math.round(1.3 * type);
      const shade = color ? ink(color as string, at, middle) : tone || !inked ? tones[tone ?? under].bright : undefined, rows = Math.floor(height / line);
      if (!text.includes("\n") && (rows < 2 || type * instruments.measure(text) <= width))
        return draw.text(text, at, middle + 0.36 * type, { size: type, align: paneAlign(align), maxWidth: width, ...shade && { color: shade }, ...font && { code: true } });
      const words = gp.text(text).width("100%").shrink(0).fontSize(type).style({ text: { line_height: length(line), line_clamp: max(1, rows), text_overflow: { Truncate: "…" }, text_align: { start: "Left", center: "Center", end: "Right" }[align ?? "center"], ...shade && { color: shade } } });
      if (font) words.fontFamily("monospace");
      put(placed(gp.div(), [x, y, width, height]).justifyCenter().overflowHidden().child(words) as Element);
    }

    function show(value: unknown, x: number, y: number, width?: number, height?: number, look: PenLook = {}): Laid {
      const { type, id, size: large = typeof value === "number" ? 15 : 14, align, color, ...own } = look;
      const name = typeof type === "string" ? type : undefined, kind = name === undefined ? type as Kind | undefined ?? currentCard().kindOf(value) : undefined;
      if (kind && Array.isArray(value) && value.length === 3 && members(kind).some(({ name }) => name === "color")) value = current().shades.from(value) ?? value;
      const { unit, step } = { ...members(kind).find(({ type }) => type === "number"), ...given({ unit: look.unit, step: look.step }) };
      if (width === undefined) {
        width = Math.ceil(large * instruments.measure(inWords(value, unit, kind))) + 2;
        x -= width * spread(align);
      }
      if (height === undefined) {
        height = Math.round(1.3 * large);
        y -= height / 2;
      }
      let box: Vector4 = [x, y, width, height];
      const view = gp.view({ x, y, width, height }, 1), place = (frame: { readonly box?: Vector4; readonly scale: number; at(point: Vector2): Vector2; from(place: Vector2): Vector2 }): Laid =>
        ({ box: frame.box ?? box, scale: frame.scale, at: point => frame.at(point), from: point => frame.from(point) });
      const { fill, stroke, lift, glow, opacity, radius, width: weight, onPress, onDrag, onRightPress, cursor, font, ...options } = own;
      const at = { ...area, at: [x, y] as Vector2 };
      const mount = (field: Element) => {
        put(placed(id === undefined ? field : field.id(id), box));
        if (onDrag || onRightPress || onPress === false || cursor)
          hits.push(answering(placed(gp.div(), box), { onDrag, onRightPress, cursor, ...onPress === false && { onPress } }, at));
        return place(view);
      };
      const port = name === undefined ? undefined : placeOf(name), typed = port ? currentCard().kind(port.key, port.output) : kind;
      const choices = optionsOf(onPress ? members(typed) : [], look.names);
      if (onPress && choices.options.length) {
        const wired = locked({ onPress }), sets = (value: Literal): Sets => typeof onPress === "function" ? pull => onPress({ ...pull, value }) : Object.fromEntries(Object.entries(onPress).map(([name, set]) => [name, typeof set === "function" ? (pull: object) => (set as (pull: object) => unknown)({ ...pull, value }) : set]));
        const keys = choices.options.map((option, i) => ({ option, print: choices.labels[i] }));
        const { root } = select({ binding: name ?? id ?? `${x},${y}`, groups: [{ keys }], width, tall: height, sets }, value, wired);
        return mount(new Element({ children: [root as Data] }));
      }
      if (name !== undefined || type && (typeof value === "number" || typeof value === "string")) {
        if (name !== undefined && fill === "knob") {
          const side = min(width, height);
          box = [x + (width - side) / 2, y + (height - side) / 2, side, side];
          return mount(knobFor(name));
        }
        const bare = !!(fill || stroke);
        if (bare) shape({ box, radius }, { fill, stroke, lift, glow, opacity, width: weight, color });
        const dress = given({ bare, color: pairs(color, color => ink(color as string, x, y)), size: look.size, align: look.align && paneAlign(align) });
        if (name !== undefined) {
          const field = fieldFor(name, { label: "", ...options }, dress);
          if (onPress) {
            const seat = field.seat!;
            field.seat = { ...seat, make(...args) {
              const made = seat.make(...args), root = made.root instanceof Element ? made.root : new Element(made.root);
              return { ...made, root: root.onPress(onPress) };
            } };
          }
          return mount(field);
        }
        const shapeOf = members(kind).find(kind => kind.type === typeof value);
        const binding = id ?? `${x},${y}`, rules = typeof value === "number" ? ruled(shapeOf, { ...options, from: value }) : undefined;
        const edit = onPress ? given({ binding, rules }) : undefined;
        const { root } = pane(value, edit, { ...dress, key: binding, width, height, unit: rules?.unit, format: rules?.profile, hint: rules ? undefined : look.hint ?? shapeOf?.hint ?? "" });
        const field = new Element(root);
        return mount(onPress ? field.onPress(onPress) : field);
      }
      let frame: Laid | undefined;
      const print = () => {
        frame = body(value, box, { ...look, align, size: large, unit, step }, kind);
      };
      if (own.fill || own.stroke || own.lift || own.glow || handed(own)) shape({ box, radius: own.radius, value }, { ...own, color: own.fill === "key" || own.fill === "down" || own.fill === "handle" ? color : undefined }, own.fill === "knob" ? undefined : print, large, align);
      else seen(own.opacity, print);
      return frame ?? place(view);

      function body(value: unknown, box: Vector4, look: PenLook, kind?: Kind): Laid {
        const [x, y, width, height] = box, [mx, my] = [x + width / 2, y + height / 2], tone = over(mx, my) ?? under, color = own.fill === "key" || own.fill === "down" || own.fill === "handle" ? undefined : pairs(look.color, color => ink(color as string, mx, my));
        const whole = place(view), fitted = (size: Size, middle: Vector2 = [0, 0]) => gp.fit(size, { x, y, width, height }, 0, middle);
        if (value === null || value === undefined) {
          const fault = media().nodeError(), roomy = width >= 120 && height >= 50;
          if (!roomy) return write("—", box, { ...look, color: color ?? "faint" }), whole;
          put(placed(instruments.face(width, height, p => fault ? instruments.complain(p, fault) : p.note("—", given({ color, x: look.align && !currentCard().context.busy ? 10 + (width - 20) * spread(look.align) : undefined }))), box) as Element);
          return whole;
        }
        if (typeof value === "boolean") return p.lamp(value, x + max(9, min(width - 9, width * spread(look.align))), my, max(3, min(7, height / 2 - 2)), color), whole;
        if (isNumber(value)) {
          const shade = color ?? (tone === "glass" ? mint : tones[tone].bright);
          return p.number(value, { x, y: my, width, align: paneAlign(look.align), size: look.size, color: shade, clocks: Reflect.has(look, Symbol.for("gemma.clock")), ...formatOf(look), ...look.id !== undefined && { key: look.id } }), whole;
        }
        if (typeof value === "string") return write(value, box, look), whole;
        if (isColored(value, kind)) return p.swatch(value, x, y, width, height), whole;
        const medium = screenOf(value), model = medium === "mesh" && media().model(value as Mesh);
        if (medium === "texture" || model) {
          const picture = model || value as Picture, frame = fitted(picture), [left, top, w, h] = frame.box;
          const fault = media().mediaError(picture, pictureRoom(w, h, left, top));
          if (fault) put(placed(instruments.face(width, height, p => instruments.complain(p, fault)), box) as Element);
          else p.picture(picture, x, y, width, height, { backed: !model });
          return place(frame);
        }
        if (medium === "sound") return p.wave(value as Sound, x, my, width, height, color ?? mint, tones[tone].fault), whole;
        if (medium === "mesh") {
          try {
            put(placed(gp.div().child(modelled(value as Mesh, width, height)), box) as Element);
          } catch (error) {
            if (error && typeof error === "object" && "passing" in error) throw error;
            const text = error instanceof Error ? error.message : String(error);
            put(placed(instruments.face(width, height, p => instruments.complain(p, text)), box) as Element);
          }
          return whole;
        }
        if (medium === "drawing") {
          const { middle, markup, ...size } = media().sketch(value), frame = fitted(size, middle), share = min(1, 1024 / max(width, height)), [w, h] = [width, height].map(n => max(1, Math.round(n * share)));
          put(placed(gp.svg(`<svg viewBox="0 0 ${width} ${height}">${markup({ width, height, scale: frame.scale, center: middle, id: `d${x},${y}-` })}</svg>`, { width: w, height: h }), box));
          return place({ ...frame, box: gp.fit(size, { x, y, width, height }).box });
        }
        return write(inWords(value, unit, kind), box, { ...look, color: color ?? (tone === "glass" ? "cable" : undefined) }), whole;
      }
    }

    function lookOf(look: PenLook | Tint = {}, holds = false): PenLook {
      checkShapes(++draw.shapes);
      if (holds || !isTint(look) && handed(look)) turn++;
      if (isTint(look)) return { fill: look };
      if (Object.hasOwn(look, "onPress")) checkPress(look.onPress);
      return look;
    }
    return {
      rect(x, y, width, height, look, inside) {
        const own = lookOf(look, !!inside);
        shape({ box: [x, y, width, height], radius: own.radius }, own, inside);
      },
      circle: (x, y, radius, look, inside) => shape({ box: [x - radius, y - radius, 2 * radius, 2 * radius], round: true }, lookOf(look, !!inside), inside),
      path: (d, look) => way(d, lookOf(look)),
      show: (value, x, y, width, height, look) => show(value, x, y, width, height, lookOf(look, true)),
      finish: flush,
    };
  }
  const inWords = (value: unknown, unit?: string, kind = currentCard().kindOf(value)): string => isNumber(value) ? instruments.numberText(value, { ...formatOf({ unit }), digits: 6 })
    : isColored(value, kind) ? gp.hex(value).toUpperCase() : typeof value === "string" ? value : instruments.caption(value, { letters: 48, shape: kind });

  function painted(width: number, height: number, paint: Parameters<Kit["canvas"]>[2]) {
    const tag = Object.prototype.toString.call(paint);
    if (tag === "[object AsyncFunction]" || tag === "[object AsyncGeneratorFunction]") throw TypeError("Canvas painting must be synchronous");
    const pending = tag === "[object GeneratorFunction]" && currentCard().canvases;
    if (pending) {
      const draw = new Drawing();
      function* work() {
        const pen = penOf(instruments.tools({ width, height, draw }));
        const steps = paint(pen);
        if (steps) yield* steps;
        pen.finish();
      }
      pending.push(work());
      return instruments.face(width, height, p => Object.assign(p.draw, draw)).size(width, height).shrink(0) as Element;
    }
    return instruments.face(width, height, p => {
      const pen = penOf(p);
      const result = paint(pen);
      if (result && "then" in Object(result)) throw TypeError("Canvas painting must be synchronous");
      if (result && typeof result.next === "function") {
        while (!result.next().done) {}
      }
      pen.finish();
    }).size(width, height).shrink(0) as Element;
  }
  return { painted, inWords, isColored };
})();

function grid(p: Pen, left: number, top: number, right: number, bottom: number, columns = 8, rows = 4) {
  const up = Array.from({ length: columns + 1 }, (_, i) => `M${left + (right - left) * i / columns} ${top}V${bottom}`);
  const across = Array.from({ length: rows + 1 }, (_, i) => `M${left} ${top + (bottom - top) * i / rows}H${right}`);
  p.path([...up, ...across].join(""), { stroke: "faint", opacity: 0.4 });
}

function runKey(port: "start" | "reset", down: boolean, width: number, press?: (held: boolean) => void) {
  const key = (width: number) => painted(width, 34, p => {
    const x = width / 2, y = down ? 19 : 16, play = port === "start";
    p.rect(0, 0, width, 34, given({ fill: down ? "down" : "key", color: play ? "#c5261e" : undefined }));
    p.path(play ? `M${x - 5} ${y - 7}l12 7 -12 7Z` : `M${x + 6} ${y - 7}l-10 7 10 7ZM${x - 7} ${y - 7}h2.5v14h-2.5Z`, { fill: play ? "#ffffff" : "bright" });
  }).onDrag(({ held }) => press ? press(held) : { [port + "Pressed"]: held }).cursor("pointer");
  return Object.assign(key(width), { button: { port, make: (width: number) => ({ width, height: 34, root: key(width) }) } });
}
