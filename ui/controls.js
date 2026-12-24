const keyPadding = 2;
const keyBedRadius = corners.control + keyPadding;

const stretched = (height, paint) => gp.canvas(({ draw }) => paint(draw), { width: 30, height })
  .width("auto").absolute().left(0).right(0).height(height);
function selectorFrame(body) {
  const { linear } = gp, { tint } = instruments;
  const box = () => gp.div().absolute();
  const ring = (inset, width, color) => box().inset(inset).rounded(keyBedRadius - inset).border(width, color);
  return box().inset(-keyPadding)
    .child(ring(0, 4, tint(body, -0.68)))
    .child(ring(0.8, 2.4, body))
    .child(stretched(2.4, draw => draw.rect(0, 0, 30, 2.4, {
      radius: 1.2, fill: linear(tint(body, 0.62), body),
    })).left(keyBedRadius).right(keyBedRadius).top(0.8))
    .child(gp.row().absolute().left(0).right(0).bottom(0.8).height(2.4).justifyCenter()
      .child(gp.canvas(({ draw }) => {
        for (let x = 1; x < 16; x += 3) {
          draw.rect(x, 0.2, 1.1, 2, { fill: tint(body, -0.55) });
          draw.rect(x + 1.1, 0.2, 0.7, 2, { fill: tint(body, 0.55) });
        }
      }, { width: 15, height: 2.4 }).size(15, 2.4)));
}

function plate(draw, x, y, width, height, radius, driven) {
  const { linear } = gp;
  draw.rect(x, y, width, height, { radius, fill: driven ? linear("#101a1e", "#243537") : "#f7f3e4" });
  if (!driven) draw.rect(x, y, width, 8, { radius, fill: linear("#0b101380", "#0b101300") });
}

function choiceFrame(color, driven) {
  if (!driven) return selectorFrame(color);
  const { mint } = instruments;
  return gp.div().absolute().inset(1.5).rounded(keyBedRadius - keyPadding - 1).bg(gp.fade(mint, 0.12)).border(1, gp.fade(mint, 0.45));
}

function cellEdges(labels, width) {
  const words = labels.map(label => 13 * instruments.measure(label)), cell = (width - 2 * keyPadding) / words.length;
  const air = Math.max(0, cell - words.reduce((sum, word) => sum + word, 0) / words.length), roomy = cell - Math.max(...words) >= 14;
  let end = 0;
  const edges = [0, ...words.map(word => end += roomy ? cell : word + air)];
  return edges.map(edge => edge / end);
}

function select(w, value, driven) {
  const labels = w.labels ?? w.options, last = labels.length - 1, { ink, mint, low, dim } = instruments;
  const at = w.options.indexOf(value), print = i => w.locked ? "#8d8d83" : !driven ? ink : i === at ? mint : low;
  const box = () => gp.div().absolute(), frame = () => choiceFrame(w.color ?? "#75baff", driven);
  const target = at < 0 && last ? 0.5 : Math.max(at, 0);
  const key = w.action?.name ?? w.binding;
  const stop = w.wrap === false ? instruments.travel(`strip:${key}:${w.index ?? ""}:${last}`, target) : target;
  const carrier = w.wrap === false ? last : Math.ceil(stop);
  const edges = w.wrap === false && !w.action ? cellEdges(labels, w.width ?? fieldSize.width) : [0, ...labels.map((_, i) => (i + 1) / labels.length)];
  const edge = n => edges[Math.floor(n)] + (n % 1) * ((edges[Math.floor(n) + 1] ?? 1) - edges[Math.floor(n)]);
  const cells = labels.map((label, i) => {
    const share = edges[i + 1] - edges[i], cell = gp.row().flex1().grow(share * labels.length).minWidth(0).height("100%").relative().justifyCenter();
    if (!w.action) cell.cursor("pointer").onPress(ui.set(w.binding, w.options[i]));
    if (i === 0 && w.wrap === false) {
      cell.child(stretched(30, draw => plate(draw, 0, 0, 30, 30, keyBedRadius - keyPadding, driven)).right("auto").width(100 / share + "%").top(0));
    } else if (w.wrap !== false) {
      cell.child(stretched(26, draw => plate(draw, 0, 0, 30, 26, 0, driven)).right(i < last ? -0.6 : 0).top(2));
    }
    if (i && w.wrap === false) cell.child(box().left(-0.5).top(9).bottom(9).width(1).bg(driven ? dim : "#8c8977"));
    cell.child(gp.text(label).truncate().color(print(i)).weight(600).fontSize(13));
    if (i === carrier) cell.child(box().top(0).bottom(0).left(100 * (edge(stop) - edges[i]) / share + "%")
      .width(100 * (edge(stop + 1) - edge(stop)) / share + "%").child(frame()));
    return cell;
  });
  if (w.action) {
    const glass = box().inset(0);
    cells.push(w.locked ? glass.cursor("OperationNotAllowed").onPress(w.action) : glass.cursor("pointer").onDrag(w.action));
  }
  const slot = ui.fill({ width: w.width, height: 34 }, gp.row().sizeFull().padding(keyPadding)
    .rounded(keyBedRadius).bg("#202628").children(cells));
  const group = { ...slot, ...(w.unused && { unused: true }), ...(w.wrap !== false && { keys: { labels, inset: keyPadding, gap: 0 } }) };
  return w.label ? { ...group, label: w.label } : group;
}

function entry(w, list) {
  const { options, index, missing } = w, length = Math.max(list.length, index + 1);
  const lists = options.map(option => Array.from({ length }, (_, i) => i === index ? option : list[i] ?? missing));
  return [{ ...w, options: lists, labels: w.labels ?? options }, lists[options.indexOf(list[index] ?? missing)]];
}

function openEdit({ rules, ...edit }, config) {
  if (edit.text !== undefined) return edit;
  const value = rules.from ?? valueAt(config[edit.binding], edit.path), numeric = Number.isFinite(value) || Object.keys(rules).length > 0;
  if (value != null && typeof value !== (numeric ? "number" : "string")) throw TypeError("Expected a number or a text to edit");
  return numeric ? { ...edit, rules, text: formatNumber(rules.profile, value, rules).edit } : { ...edit, text: value ?? "" };
}

function editedNumber({ config, start, binding, path, rules, text, at, pixels }) {
  const { from, min = -Infinity, max = Infinity, unit } = rules, name = rules.profile ?? "default", integer = name === "integer";
  const profile = numberProfiles[name], options = { ...rules, integer }, held = config => from ?? valueAt(config[binding], path) ?? 0;
  if (!profile || !Number.isFinite(held(config))) throw TypeError("Invalid number binding");
  const typed = text?.trim();
  let value = typed !== undefined ? profile.parse(unit && typed.endsWith(unit) ? typed.slice(0, -unit.length) : typed, held(config))
    : at !== undefined ? placed(at, options) : profile.scrub(held(start), pixels, options);
  if (!Number.isFinite(value)) throw profile.hint ?? "Enter a number, for example 12.5.";
  if (integer) value = Math.min(Number.MAX_SAFE_INTEGER, Math.max(Number.MIN_SAFE_INTEGER, Math.round(value)));
  return Math.min(max, Math.max(min, value));
}
function editSetting(event) {
  const { config, binding, path, rules, text, first } = event, held = valueAt(config[binding], path);
  const clears = first !== undefined && valueAt(first, path) == null;
  return { [binding]: replaceAt(config[binding], path, rules ? editedNumber(event) : typeof held === "string" ? text : colors.typed(text, held, clears)) };
}

function lower(w, env, at) {
  if (w.type === "ports") return { ...w, widget: lower(w.widget, env, at) };
  if (w.children) return { ...w, children: w.children.map((child, i) => lower(child, env, at + "/" + i)) };
  const key = w.binding;
  const bound = () =>
    Object.hasOwn(env.driven, key)
      ? env.driven[key]
      : Object.hasOwn(env.masked, key)
        ? env.merged[key]
        : env.config[key];
  switch (w.type) {
    case "readout":
      return instruments.pane(w.source ? env.read(w.source) : w.value, undefined, { ...w, key: at, shape: w.source && env.shape(w.source) });
    case "number": {
      const { path, rules, action, label = env.words(key) } = w, live = Object.hasOwn(env.driven, key) || !!env.masked[key]?.[readPath(path)[0]];
      const held = live ? bound() : env.config[key], part = Number.isFinite(held) ? held : valueAt(held, path);
      const cut = path.lastIndexOf("/"), list = rules.from === undefined && cut >= 0 && valueAt(held, path.slice(0, cut));
      const value = rules.from ?? (typeof part === "boolean" ? Number(part) : part), field = live || value === undefined ? null : given({ binding: key, path, rules, action });
      const unused = w.unused || Array.isArray(list) && path.slice(cut + 1) >= list.length;
      return { ...instruments.pane(value, field, { ...w, key: at, label, unused, format: rules.profile, unit: rules.unit }), binding: key };
    }
    case "textLine": {
      const live = Object.hasOwn(env.driven, key), { label = env.words(key) } = w;
      return { ...instruments.pane(live ? env.driven[key] : env.config[key], live ? null : { binding: key, path: "" }, { ...w, label }), binding: key };
    }
    case "select": {
      const [strip, value] = w.index === undefined ? [w, bound()] : entry(w, bound() ?? []);
      return { ...select(strip, value, Object.hasOwn(env.driven, key)), binding: key };
    }
    default:
      return w;
  }
}
