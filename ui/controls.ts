const keyPadding = 2, keyBedRadius = corners.control + keyPadding, keyAir = 8, keyGap = 8;

const stretched = (height: number, paint: (draw: Paper) => void) => gp.canvas(({ draw }) => paint(draw), { width: 30, height })
  .width("auto").absolute().left(0).right(0).height(height);
function choiceFrame(driven: boolean, wrong?: boolean) {
  const { linear } = gp, { tint, mint } = instruments, color = wrong ? instruments.red : instruments.amber, box = () => gp.div().absolute();
  if (driven) return box().inset(0).rounded(corners.control).bg(gp.fade(mint, 0.12)).border(1, gp.fade(mint, 0.45));
  const ring = (inset: number, width: number, color: string) => box().inset(inset).rounded(keyBedRadius - inset).border(width, color);
  return box().inset(-keyPadding)
    .child(ring(0, 4, tint(color, -0.68)))
    .child(ring(0.8, 2.4, color))
    .child(stretched(2.4, draw => draw.rect(0, 0, 30, 2.4, {
      radius: 1.2, fill: linear(tint(color, 0.62), color),
    })).left(keyBedRadius).right(keyBedRadius).top(0.8))
    .child(gp.row().absolute().left(0).right(0).bottom(0.8).height(2.4).justifyCenter()
      .child(gp.canvas(({ draw }) => {
        for (let x = 1; x < 16; x += 3) {
          draw.rect(x, 0.2, 1.1, 2, { fill: tint(color, -0.55) });
          draw.rect(x + 1.1, 0.2, 0.7, 2, { fill: tint(color, 0.55) });
        }
      }, { width: 15, height: 2.4 }).size(15, 2.4)));
}

const word = (text: string, color: string) => gp.text(text).truncate().fontSize(13).color(color);
const wordWidth = (text: string) => 12 * instruments.measure(text);
const wordsOf = ({ keys }: Group) => keys.map(({ print }) => wordWidth(print) + keyAir);
const inRow = (group: Group) => wordsOf(group).reduce((sum, width) => sum + width, 2 * keyPadding);
const atLeast = (group: Group) => Math.max(...wordsOf(group)) + 2 * keyPadding;
const abreast = (groups: readonly Group[], need: (group: Group) => number) => groups.length * Math.max(...groups.map(need)) + (groups.length - 1) * spacing.normal;
function besides({ label, groups, width }: Select, room: number) {
  const inset = label ? Math.ceil(wordWidth(label)) + keyGap : 0;
  return inset && inset + abreast(groups, inRow) <= (width ?? room) ? inset : 0;
}

function seated(groups: readonly Group[], left: number, top: number, width: number, high?: number, tall?: number) {
  const bed = (width - (groups.length - 1) * spacing.normal) / groups.length, room = bed - 2 * keyPadding;
  const single = abreast(groups, inRow) <= width, most = Math.max(...groups.map(({ keys }) => keys.length));
  const least = Math.ceil(most / Math.max(1, Math.floor(room / Math.max(...groups.flatMap(wordsOf)))));
  const rows = single ? 1 : most % least && most % (least + 1) === 0 && most / (least + 1) >= 2 ? least + 1 : least, pitch = high ?? (tall ? (tall - 2 * keyPadding) / rows : single ? 30 : 27);
  const beds = groups.map((group, g) => {
    const words = wordsOf(group), columns = single ? words.length : Math.ceil(most / rows), cell = room / columns;
    const spare = single && cell - Math.max(...words) < 6 && cell - words.reduce((sum, word) => sum + word, 0) / columns;
    const start = left + g * (bed + spacing.normal);
    let next = 0;
    const seats = group.keys.map((key, i) => {
      const x = i % columns ? next : start + keyPadding, w = spare === false ? cell : words[i] + spare;
      next = x + w;
      return { ...key, x, y: top + keyPadding + Math.floor(i / columns) * pitch, w };
    });
    return { label: group.label, x: start, seats };
  });
  return { bed, beds, pitch, height: rows * pitch + 2 * keyPadding };
}

function keyboard(w: Select, value: unknown, driven: boolean) {
  const { ink, legend, amber, mint, low, dim } = instruments, { linear } = gp, { binding, label, width = fieldSize.width, inset = 0 } = w;
  const groups = w.groups.length > 1 || inset ? w.groups : [{ ...w.groups[0], label }], top = groups.some(({ label }) => label) ? 21 : 0;
  const { bed, beds, pitch, height: tall } = seated(groups, inset, top, width - inset, w.pitch, w.tall), height = top + tall, share = (n: number): Length => `${100 * n / width}%`;
  const put = (element: Element, x: number, y: number, w: number, h: number) => element.absolute().left(share(x)).top(y).width(share(w)).height(h);
  const board = gp.div().sizeFull().relative().child(gp.canvas(({ draw }) => {
    let rules = "";
    for (const { x, seats } of beds) {
      const plate: Vector3 = [x + keyPadding, top + keyPadding, bed - 2 * keyPadding], radius = corners.control;
      draw.rect(x, top, bed, tall, { radius: keyBedRadius, fill: "#202628" });
      draw.rect(...plate, tall - 2 * keyPadding, { radius, fill: driven ? linear("#101a1e", "#243537") : "#f7f3e4" });
      if (!driven) draw.rect(...plate, 8, { radius, fill: linear("#0b101380", "#0b101300") });
      for (const { x, y, w } of seats) {
        if (x > plate[0]) rules += `M${x} ${y + pitch / 2 - 6}v12`;
        if (y > plate[1]) rules += `M${x + 9} ${y}h${w - 18}`;
      }
    }
    if (rules) draw.path(rules, { stroke: driven ? dim : "#8c8977a0" });
  }, { width, height }).absolute().inset(0));
  if (inset) board.child(put(gp.row().child(word(label ?? "", legend)), 0, 0, inset - keyGap / 2, height));
  for (const { label, x } of beds) if (label) board.child(put(gp.row().justifyCenter().child(word(label, legend)), x, 0, bed, 16));
  const seats = beds.flatMap(({ seats }) => seats), chosen = seats.find(({ option }) => option === value);
  for (const seat of seats) {
    const key = put(gp.row().justifyCenter().rounded(corners.control), seat.x, seat.y, seat.w, pitch)
      .child(word(seat.print, seat.wrong ? wrongInk : !driven ? ink : seat === chosen ? mint : low));
    if (!driven && !seat.wrong) key.hover(look => look.bg(gp.fade(amber, 0.2))).onPress(w.sets ? w.sets(seat.option) : w.action ? ui.action(w.action, seat.option) : ui.set(binding, w.path ? replaceAt(w.whole, w.path, seat.option) : seat.option));
    board.child(key);
  }
  const bare = { ...ui.fill({ width, height }, driven ? board.locked() : board), ...(w.unused && { unused: true }) };
  const framed = ([x, y, w]: Numbers): Surface => {
    const frame = put(gp.div().child(choiceFrame(driven, chosen?.wrong)), x, y, w, pitch).build(width, height);
    return { ...bare, root: { ...bare.root, children: [...bare.root.children ?? [], frame] } };
  };
  return { seats, bare, framed, resting: new Map<Choice, Surface>() };
}

const keyboards = new Map<string, ReturnType<typeof keyboard>>();
function select(w: Select, value: unknown, driven: boolean, fault?: Refused): Surface {
  if (fault) {
    const [first, ...rest] = w.groups, option = said(heldAt(fault, w.path));
    const keys = [{ option, print: clipped(option), wrong: true }, ...first.keys];
    w = { ...w, groups: [{ ...first, keys }, ...rest], inset: 0 };
    value = option;
  }
  const print = JSON.stringify([w, driven && [value]]);
  const made = !w.sets && keyboards.get(print) || keyboard(w, value, driven);
  if (keyboards.size === 512 && !keyboards.has(print)) keyboards.clear();
  if (!w.sets) keyboards.set(print, made);
  const { seats, bare, framed, resting } = made, chosen = seats.find(({ option }) => option === value);
  if (!chosen) return bare;
  const sides = ["x", "y", "w"] as const, at = sides.map(side => instruments.travel(`choice:${w.binding}${w.path ?? ""}.${side}`, chosen[side]));
  if (sides.some((side, i) => at[i] !== chosen[side])) return framed(at);
  const still = resting.get(chosen) ?? framed(at);
  resting.set(chosen, still);
  return still;
}

const typedAs = (profile: string | undefined, { edit, unit }: Printed) => ({ text: edit, ...profile === "duration" && unit && { unit } });
function opened(edit: Edited, config: Table<unknown>): Edited {
  const value = edit.rules?.from ?? valueAt(config[edit.binding], edit.path), rules = edit.rules ?? (Number.isFinite(value) && !edit.action ? {} : undefined);
  const open = given({ ...edit, rules });
  if (edit.text !== undefined) return open;
  if (rules?.words) return { ...open, text: value ?? "" };
  if (value != null && typeof value !== (rules ? "number" : "string")) throw TypeError("Expected a number or a text to edit");
  return { ...open, ...rules ? typedAs(rules.profile, formatNumber(rules.profile, value as number | null, rules)) : { text: value ?? "" } };
}

interface Refused { readonly value: unknown }
const said = (value: unknown) => typeof value === "string" ? value : JSON.stringify(value);
const faultIn = (refused: Table<Refused>, key: string) => Object.hasOwn(refused, key) ? refused[key] : undefined;
const inFigures = (value: unknown) => value === null || Number.isFinite(value) ? value : said(value);
const clipped = (text: string) => text.length > 24 ? text.slice(0, 23) + "…" : text;
const heldAt = ({ value }: Refused, path?: string) => valueAt(value, path) ?? (value && typeof value === "object" ? null : value);
function openEdit(element: Data, config: Table<unknown>, refused: Table<Refused>) {
  const edit = element.edit as Edited, open = opened(edit, config), fault = edit.action ? undefined : faultIn(refused, edit.binding);
  element.edit = open;
  if (!fault) return;
  const value = heldAt(fault, edit.path), text = said(value);
  Object.assign(element, { text: value === null ? "—" : text, edit: { ...open, text: value === null ? "" : text }, style: { ...element.style, text: { ...element.style?.text as object, color: wrongInk } } });
}

interface Changed {
  readonly config: Table<unknown>; readonly start: Table<unknown>; readonly binding: string; readonly path: string; readonly rules: Measure; readonly gesture: Hand["gesture"];
  readonly text: string; readonly at?: number; readonly pixels?: number; readonly room?: number; readonly fine?: number; readonly first?: unknown;
}
const knobTurn = 150;
function editedNumber({ config, start, binding, path, rules, text, at, pixels = NaN, room, fine = 1 }: Omit<Changed, "text"> & { readonly text?: string }) {
  const { from, min = -Infinity, max = Infinity, step, unit } = rules, name = rules.profile ?? "default", integer = name === "integer";
  const profile = numberProfiles[name], options = { ...rules, integer }, within = (value: number) => Math.min(max, Math.max(min, value)), held = (config: Table<unknown>) => {
    const value = from ?? valueAt(config[binding], path) ?? 0;
    return rules.words ? profile?.parse(String(value).replace(",", ".")) : value as number;
  };
  if (!profile || !Number.isFinite(held(config))) throw TypeError("Invalid number binding");
  const typed = text?.trim(), begun = held(start), near = within(begun);
  if (pixels === 0 || (begun - near) * pixels > 0) return begun;
  const long = max - min, scale = room === undefined ? knobTurn : long <= 1000 * (step ?? profile.least(0)) ? room : Infinity;
  let value = typed !== undefined ? profile.parse(unit && typed.endsWith(unit) ? typed.slice(0, -unit.length) : typed, held(config))
    : at !== undefined ? placed(at, options, fine)
    : room === undefined && step !== undefined ? scrubbed(near, pixels, step)
    : drawn(near, room === undefined ? pixels / fine : pixels, { ...options, span: long < Infinity ? long / scale : 0, fine }, profile.least);
  if (!Number.isFinite(value)) throw profile.hint ?? "Enter a number, for example 12.5.";
  if (integer) value = Math.min(Number.MAX_SAFE_INTEGER, Math.max(Number.MIN_SAFE_INTEGER, Math.round(value)));
  return within(value);
}
function editedWords(event: Changed) {
  if (event.gesture !== "drag") return event.text;
  const text = String(editedNumber(event)), begun = valueAt(event.start[event.binding], event.path) as string;
  return !event.pixels ? begun : begun.includes(",") ? text.replace(".", ",") : text;
}
function editSetting(event: Changed & { readonly kind?: Kind }) {
  const { config, start, binding, path, rules, text, pixels, first, kind } = event, held = valueAt(config[binding], path);
  const prefixes = kindsAt(kind, readPath(path)).flatMap(({ address }) => address === undefined ? [] : [address]);
  const prefix = prefixes.find(prefix => typeof held === "string" && held.startsWith(prefix)) ?? prefixes[0];
  if (prefix !== undefined && typeof text === "string") return { [binding]: replaceAt(config[binding], path, media().entered(prefix, text)) };
  const clears = text?.trim() === "" && first !== undefined && valueAt(first, path) == null;
  const words = typeof held === "string" || held == null && kindsAt(kind, readPath(path)).some(part => part.type === "string");
  const next = pixels === 0 ? valueAt(start[binding], path) : clears ? null : rules ? editedNumber(event) : words ? text : colors.typed(text, held as Color | null);
  return { [binding]: replaceAt(config[binding], path, next) };
}
interface Step { readonly binding: string; readonly values: Numbers; readonly by: number; readonly from: number }
function stepSetting({ config, data: { binding, values, by, from } }: { readonly config: Table<unknown>; readonly data: Step }) {
  const held = config[binding] as number, at = values.includes(held) ? held : from, next = by > 0 ? values.find(n => n > at) : values.findLast(n => n < at);
  return next === undefined ? {} : { [binding]: next };
}
const settingActions = { "$gemma.color": colors.turn, "$gemma.step": stepSetting };

interface Env { readonly config: Table<unknown>; readonly refused: Table<Refused>; readonly driven: Table<unknown>; readonly read: (source: Source) => unknown; readonly shape: (source: Source) => Kind | undefined }
const tied = (face: Surface, { binding, label }: Seat): Surface => ({ ...face, binding, ...(label && { label }) });
function lower(w: Widget, env: Env, at: string): Widget {
  if (w.type === "ports") return { ...w, widget: lower(w.widget, env, at) };
  if (isStack(w)) return { ...w, children: w.children.map((child, i) => lower(child, env, at + "/" + i)) };
  const key = w.binding ?? "";
  const live = Object.hasOwn(env.driven, key), held = live ? env.driven[key] : env.config[key];
  const fault = live || "action" in w && w.action ? undefined : faultIn(env.refused, key), wrong = !!fault;
  switch (w.type) {
    case "readout":
      return pane(w.source ? env.read(w.source) : w.value, undefined, { ...w, key: at, shape: w.source && env.shape(w.source) });
    case "number": {
      const { path, rules, action } = w, part = Number.isFinite(held) ? held : valueAt(held, path);
      const cut = path.lastIndexOf("/"), list = rules.from === undefined && cut >= 0 && valueAt(held, path.slice(0, cut));
      const value = fault ? inFigures(heldAt(fault, path)) : rules.from ?? (typeof part === "boolean" ? Number(part) : part), field = live || value === undefined ? null : given({ binding: key, path, rules, action });
      const unused = w.unused || Array.isArray(list) && Number(path.slice(cut + 1)) >= list.length;
      const peers = Array.isArray(list) && list.length < 5 && list.every(Number.isFinite) ? list : [];
      return tied(pane(value, field, { ...w, key: at, unused, peers, wrong, format: rules.profile, unit: rules.unit, sign: w.sign as readonly Command[] | undefined }), w);
    }
    case "textLine": {
      const text = printedText(held, textOf(key));
      return tied(pane(fault ? said(fault.value) : text, live ? null : { binding: key, path: "" }, { ...w, press: w.press && press(w.press.type, w.press), wrong }), w);
    }
    case "select":
      return tied(select(w, w.from === undefined ? held : w.from, live, fault), w);
    default:
      return w;
  }
}
