const keyPadding = 2, keyBedRadius = corners.control + keyPadding, keyAir = 8, keyGap = 8;

const stretched = (height, paint) => gp.canvas(({ draw }) => paint(draw), { width: 30, height })
  .width("auto").absolute().left(0).right(0).height(height);
function choiceFrame(driven) {
  const { linear } = gp, { tint, amber, mint } = instruments, box = () => gp.div().absolute();
  if (driven) return box().inset(0).rounded(corners.control).bg(gp.fade(mint, 0.12)).border(1, gp.fade(mint, 0.45));
  const ring = (inset, width, color) => box().inset(inset).rounded(keyBedRadius - inset).border(width, color);
  return box().inset(-keyPadding)
    .child(ring(0, 4, tint(amber, -0.68)))
    .child(ring(0.8, 2.4, amber))
    .child(stretched(2.4, draw => draw.rect(0, 0, 30, 2.4, {
      radius: 1.2, fill: linear(tint(amber, 0.62), amber),
    })).left(keyBedRadius).right(keyBedRadius).top(0.8))
    .child(gp.row().absolute().left(0).right(0).bottom(0.8).height(2.4).justifyCenter()
      .child(gp.canvas(({ draw }) => {
        for (let x = 1; x < 16; x += 3) {
          draw.rect(x, 0.2, 1.1, 2, { fill: tint(amber, -0.55) });
          draw.rect(x + 1.1, 0.2, 0.7, 2, { fill: tint(amber, 0.55) });
        }
      }, { width: 15, height: 2.4 }).size(15, 2.4)));
}

const word = (text, color) => gp.text(text).truncate().fontSize(13).color(color);
const wordWidth = text => 12 * instruments.measure(text);
const wordsOf = ({ keys }) => keys.map(({ print }) => wordWidth(print) + keyAir);
const inRow = group => wordsOf(group).reduce((sum, width) => sum + width, 2 * keyPadding);
const atLeast = group => Math.max(...wordsOf(group)) + 2 * keyPadding;
const abreast = (groups, need) => groups.length * Math.max(...groups.map(need)) + (groups.length - 1) * spacing.normal;
function besides({ label, groups, width }, room) {
  const inset = label ? Math.ceil(wordWidth(label)) + keyGap : 0;
  return inset && inset + abreast(groups, inRow) <= (width ?? room) ? inset : 0;
}

function seated(groups, left, top, width, high) {
  const bed = (width - (groups.length - 1) * spacing.normal) / groups.length, room = bed - 2 * keyPadding;
  const single = abreast(groups, inRow) <= width, most = Math.max(...groups.map(({ keys }) => keys.length));
  const least = Math.ceil(most / Math.max(1, Math.floor(room / Math.max(...groups.flatMap(wordsOf)))));
  const rows = single ? 1 : most % least && most % (least + 1) === 0 && most / (least + 1) >= 2 ? least + 1 : least, pitch = high ?? (single ? 30 : 27);
  const beds = groups.map((group, g) => {
    const words = wordsOf(group), columns = single ? words.length : Math.ceil(most / rows), cell = room / columns;
    const spare = single && cell - Math.max(...words) < 6 && cell - words.reduce((sum, word) => sum + word, 0) / columns;
    const start = left + g * (bed + spacing.normal);
    let next;
    const seats = group.keys.map((key, i) => {
      const x = i % columns ? next : start + keyPadding, w = spare === false ? cell : words[i] + spare;
      next = x + w;
      return { ...key, x, y: top + keyPadding + Math.floor(i / columns) * pitch, w };
    });
    return { label: group.label, x: start, seats };
  });
  return { bed, beds, pitch, height: rows * pitch + 2 * keyPadding };
}

function keyboard(w, value, driven) {
  const { ink, legend, amber, mint, low, dim } = instruments, { linear } = gp, { binding, label, width, inset = 0 } = w;
  const groups = w.groups.length > 1 || inset ? w.groups : [{ ...w.groups[0], label }], top = groups.some(({ label }) => label) ? 21 : 0;
  const { bed, beds, pitch, height: tall } = seated(groups, inset, top, width - inset, w.pitch), height = top + tall, share = n => 100 * n / width + "%";
  const put = (element, x, y, w, h) => element.absolute().left(share(x)).top(y).width(share(w)).height(h);
  const board = gp.div().sizeFull().relative().child(gp.canvas(({ draw }) => {
    let rules = "";
    for (const { x, seats } of beds) {
      const plate = [x + keyPadding, top + keyPadding, bed - 2 * keyPadding], radius = corners.control;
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
  if (inset) board.child(put(gp.row().child(word(label, legend)), 0, 0, inset - keyGap / 2, height));
  for (const { label, x } of beds) if (label) board.child(put(gp.row().justifyCenter().child(word(label, legend)), x, 0, bed, 16));
  const seats = beds.flatMap(({ seats }) => seats), chosen = seats.find(({ option }) => option === value);
  for (const seat of seats) {
    const key = put(gp.row().justifyCenter().rounded(corners.control), seat.x, seat.y, seat.w, pitch)
      .child(word(seat.print, !driven ? ink : seat === chosen ? mint : low));
    if (!driven) key.hover(look => look.bg(gp.fade(amber, 0.2))).onPress(w.action ? ui.action(w.action, seat.option) : ui.set(binding, seat.option));
    board.child(key);
  }
  const bare = { ...ui.fill({ width, height }, driven ? board.locked() : board), ...(w.unused && { unused: true }) };
  const framed = (x, y, w) => {
    const frame = put(gp.div().child(choiceFrame(driven)), x, y, w, pitch).build(width, height);
    return { ...bare, root: { ...bare.root, children: [...bare.root.children, frame] } };
  };
  return { seats, bare, framed, resting: new Map() };
}

const keyboards = new Map();
function select(w, value, driven) {
  const print = JSON.stringify([w, driven && [value]]);
  if (!keyboards.has(print)) {
    if (keyboards.size === 512) keyboards.clear();
    keyboards.set(print, keyboard(w, value, driven));
  }
  const { seats, bare, framed, resting } = keyboards.get(print), chosen = seats.find(({ option }) => option === value);
  if (!chosen) return bare;
  const sides = ["x", "y", "w"], at = sides.map(side => instruments.travel(`choice:${w.binding}.${side}`, chosen[side]));
  if (sides.some((side, i) => at[i] !== chosen[side])) return framed(...at);
  if (!resting.has(chosen)) resting.set(chosen, framed(...at));
  return resting.get(chosen);
}

const typedAs = (profile, { edit, unit }) => ({ text: edit, ...profile === "duration" && unit && { unit } });
function openEdit({ rules, ...edit }, config) {
  const value = rules.from ?? valueAt(config[edit.binding], edit.path), numeric = Object.keys(rules).length > 0 || Number.isFinite(value) && !edit.action;
  if (edit.text !== undefined) return numeric ? { ...edit, rules } : edit;
  if (rules.words) return { ...edit, rules, text: value ?? "" };
  if (value != null && typeof value !== (numeric ? "number" : "string")) throw TypeError("Expected a number or a text to edit");
  if (!numeric) return { ...edit, text: value ?? "" };
  const print = formatNumber(rules.profile, value, rules);
  return { ...edit, rules, ...typedAs(rules.profile, print) };
}

function editedNumber({ config, start, binding, path, rules, text, at, pixels, room, fine }) {
  const { from, min = -Infinity, max = Infinity, unit } = rules, name = rules.profile ?? "default", integer = name === "integer";
  const profile = numberProfiles[name], options = { ...rules, integer }, within = value => Math.min(max, Math.max(min, value)), held = config => {
    const value = from ?? valueAt(config[binding], path) ?? 0;
    return rules.words ? profile?.parse(String(value).replace(",", ".")) : value;
  };
  if (!profile || !Number.isFinite(held(config))) throw TypeError("Invalid number binding");
  const typed = text?.trim(), begun = held(start), near = within(begun);
  if (pixels === 0 || (begun - near) * pixels > 0) return begun;
  let value = typed !== undefined ? profile.parse(unit && typed.endsWith(unit) ? typed.slice(0, -unit.length) : typed, held(config))
    : at !== undefined ? placed(at, options, fine)
    : room !== undefined ? drawn(near, pixels, { ...options, room, fine }, profile.least) : scrubbed(near, pixels, rules.step);
  if (!Number.isFinite(value)) throw profile.hint ?? "Enter a number, for example 12.5.";
  if (integer) value = Math.min(Number.MAX_SAFE_INTEGER, Math.max(Number.MIN_SAFE_INTEGER, Math.round(value)));
  return within(value);
}
function editedWords(event) {
  if (event.gesture !== "drag") return event.text;
  const text = String(editedNumber(event)), begun = valueAt(event.start[event.binding], event.path);
  return !event.pixels ? begun : begun.includes(",") ? text.replace(".", ",") : text;
}
function editSetting(event) {
  const { config, binding, path, rules, text, first } = event, held = valueAt(config[binding], path);
  const clears = first !== undefined && valueAt(first, path) == null;
  return { [binding]: replaceAt(config[binding], path, rules ? editedNumber(event) : typeof held === "string" ? text : colors.typed(text, held, clears)) };
}
function stepSetting({ config, data: { binding, values, by, from } }) {
  const at = values.includes(config[binding]) ? config[binding] : from, next = by > 0 ? values.find(n => n > at) : values.findLast(n => n < at);
  return next === undefined ? {} : { [binding]: next };
}
const settingActions = { "$gemma.color": colors.turn, "$gemma.step": stepSetting };

const tied = (face, { binding, label }) => ({ ...face, binding, ...(label && { label }) });
function lower(w, env, at) {
  if (w.type === "ports") return { ...w, widget: lower(w.widget, env, at) };
  if (w.children) return { ...w, children: w.children.map((child, i) => lower(child, env, at + "/" + i)) };
  const key = w.binding;
  const bound = () =>
    Object.hasOwn(env.driven, key)
      ? env.driven[key]
      : env.config[key];
  switch (w.type) {
    case "readout":
      return pane(w.source ? env.read(w.source) : w.value, undefined, { ...w, key: at, shape: w.source && env.shape(w.source) });
    case "number": {
      const { path, rules, action } = w, live = Object.hasOwn(env.driven, key);
      const held = live ? bound() : env.config[key], part = Number.isFinite(held) ? held : valueAt(held, path);
      const cut = path.lastIndexOf("/"), list = rules.from === undefined && cut >= 0 && valueAt(held, path.slice(0, cut));
      const value = rules.from ?? (typeof part === "boolean" ? Number(part) : part), field = live || value === undefined ? null : given({ binding: key, path, rules, action });
      const unused = w.unused || Array.isArray(list) && path.slice(cut + 1) >= list.length;
      const peers = Array.isArray(list) && list.length < 5 && list.every(Number.isFinite) ? list : [];
      return tied(pane(value, field, { ...w, key: at, unused, peers, format: rules.profile, unit: rules.unit }), w);
    }
    case "textLine": {
      const live = Object.hasOwn(env.driven, key);
      return tied(pane(live ? env.driven[key] : env.config[key], live ? null : { binding: key, path: "" }, w), w);
    }
    case "select":
      return tied(select(w, w.from === undefined ? bound() : w.from, Object.hasOwn(env.driven, key)), w);
    default:
      return w;
  }
}
