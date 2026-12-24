const keyPadding = 2;
const keyBedRadius = nodeCorners.control + keyPadding;

function keyBank(labels, keys) {
  const gap = 0;
  const group = gp.row().sizeFull().padding(keyPadding).gap(gap)
    .rounded(keyBedRadius).bg(labels.length === 1 ? instruments.ink : "#202628")
    .children(keys);
  const slot = ui.fill({ width: labels.length === 1 ? 116 : fieldSize.width, height: 34 }, group);
  return { ...slot, keys: { labels, inset: keyPadding, gap } };
}

function choiceButton(name, action, colors, pressed) {
  return gp
    .row()
    .flex1()
    .minWidth(0)
    .height("100%")
    .cursor("pointer")
    .bg(colors.fill)
    .color(colors.ink)
    .onPress(action)
    .relative()
    .weight(600)
    .fontSize(13)
    .child(instruments.keycap(pressed, colors.fill))
    .child(gp.text(name).truncate())
    .child(gp.div().absolute().inset(0).rounded(nodeCorners.control).hover({ bg: "#ffffff24" }));
}

function button(w, value, driven) {
  const { binding, type, momentary, face, label } = w;
  const toggle = type === "toggle";
  const action = momentary ? ui.hold(binding) : toggle ? ui.flip(binding) : ui.increment(binding);
  const colors = buttonColors(w.color);
  if (face) {
    const image =
      face.type === "surface" ? face.root : { image: face, style: { size: { width: "100%", height: "100%" } } };
    const root = gp.div().cursor("pointer").onPress(action).build(face.width, face.height);
    root.children = [
      image,
      gp.div().absolute().inset(0).rounded(nodeCorners.display).hover({ bg: "#ffffff16" }).build(face.width, face.height),
    ];
    return { type: "surface", width: face.width, height: face.height, grow: false, root };
  }
  if (toggle) {
    const legend = label ?? (binding === "value" ? undefined : binding);
    const options = { driven, color: w.color ? colors.fill : undefined };
    return legend ? instruments.switchRow(binding, value, legend, options)
      : instruments.toggle(binding, value, options);
  }
  const key = choiceButton(label ?? binding, action, colors, momentary && value);
  return keyBank([label ?? binding], [key.rounded(nodeCorners.control).justifyCenter()]);
}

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
const frameColor = (color, driven) => driven ? "#a9b4b7" : buttonColors(color).fill;

function select(w, value, driven) {
  const labels = w.labels ?? w.options, { linear } = gp, last = labels.length - 1;
  const print = w.locked ? "#8d8d83" : instruments.ink;
  const box = () => gp.div().absolute(), frame = () => selectorFrame(frameColor(w.color, driven));
  const at = w.options.indexOf(value), target = at < 0 && last ? 0.5 : Math.max(at, 0);
  const key = w.action?.name ?? w.binding;
  const stop = w.wrap === false ? instruments.travel(`strip:${key}:${w.index ?? ""}:${last}`, target) : target;
  const carrier = w.wrap === false ? last : Math.ceil(stop);
  const cells = labels.map((label, i) => {
    const cell = gp.row().flex1().minWidth(0).height("100%").relative().justifyCenter();
    if (!w.action) cell.cursor("pointer").onPress(ui.set(w.binding, w.options[i]));
    if (i === 0 && w.wrap === false) {
      const radius = keyBedRadius - keyPadding;
      cell.child(stretched(30, draw => {
        draw.rect(0, 0, 30, 30, { radius, fill: "#f7f3e4" });
        draw.rect(0, 0, 30, 8, { radius, fill: linear("#0b101380", "#0b101300") });
      }).right("auto").width(100 * labels.length + "%").top(0));
    } else if (w.wrap !== false) {
      cell.child(stretched(26, draw => {
        draw.rect(0, 0, 30, 26, { fill: "#f7f3e4" });
        draw.rect(0, 0, 30, 7, { fill: linear("#0b101380", "#0b101300") });
      }).right(i < last ? -0.6 : 0).top(2));
    }
    if (i && w.wrap === false) cell.child(box().left(-0.5).top(9).bottom(9).width(1).bg("#8c8977"));
    cell.child(gp.text(label).truncate().color(print).weight(600).fontSize(13));
    if (i === carrier) cell.child(box().top(0).bottom(0).left(100 * (stop - carrier) + "%").width("100%").child(frame()));
    return cell;
  });
  if (w.action) {
    const glass = box().inset(0);
    cells.push(w.locked ? glass.cursor("OperationNotAllowed").onPress(w.action) : glass.cursor("pointer").onDrag(w.action));
  }
  const { keys, ...slot } = keyBank(labels, cells);
  if (w.width !== undefined) slot.width = w.width;
  const group = w.wrap === false ? slot : { ...slot, keys };
  return w.label ? { ...group, label: w.label } : group;
}

function entry(w, list) {
  const { options, index, missing } = w, length = Math.max(list.length, index + 1);
  const lists = options.map(option => Array.from({ length }, (_, i) => i === index ? option : list[i] ?? missing));
  return [{ ...w, options: lists, labels: w.labels ?? options }, lists[options.indexOf(list[index] ?? missing)]];
}

function editNumber(options) {
  const { config, binding, path, profile, gesture, min, max, integer, precise } = options;
  const current = valueAt(config[binding], path), rules = numberProfiles[profile];
  if (!rules || !Number.isFinite(current)) throw TypeError("Invalid number binding");
  let value;
  switch (gesture.kind) {
    case "parse": value = rules.parse(gesture.text, gesture.initial ?? current, options); break;
    case "step": value = rules.step(current, gesture.direction, options); break;
    case "scrub": value = rules.scrub(gesture.initial, gesture.pixels, gesture.fine, options); break;
    default: throw TypeError("Unknown number gesture");
  }
  if (!Number.isFinite(value)) throw rules.hint ?? "Enter a number, for example 12.5.";
  value = Math.min(max ?? Infinity, Math.max(min ?? -Infinity, value));
  if (integer) {
    value = Math.round(value);
    if (!precise) value = Math.min(Number.MAX_SAFE_INTEGER, Math.max(Number.MIN_SAFE_INTEGER, value));
  }
  return { [binding]: replaceAt(config[binding], path, value) };
}

function weightLabels(inputs, weights, active) {
  const available = new Set(active);
  const values = inputs.map((name, index) => available.has(name)
    ? weights[Array.isArray(weights) ? index : name] ?? 1 : null);
  const total = values.reduce((sum, value) => sum + (value ?? 0), 0);
  const count = values.filter(value => value !== null).length;
  return values.map(value => {
    if (value === null) return "—";
    const share = total ? value / total : 1 / count;
    const { text, unit } = formatNumber("percentage", share, { places: 0 });
    return text + unit;
  });
}

function lower(w, env) {
  if (w.type === "ports") return { ...w, widget: lower(w.widget, env) };
  if (w.children) return { ...w, children: w.children.map(child => lower(child, env)) };
  const key = w.binding;
  const bound = () =>
    Object.hasOwn(env.driven, key)
      ? env.driven[key]
      : Object.hasOwn(env.masked, key)
        ? env.input[key]
        : env.config[key];
  switch (w.type) {
    case "item": {
      const value = [w.index].flat().reduce((list, i) => list?.[i], bound()), live = Object.hasOwn(env.driven, key);
      return Number.isFinite(value) ? { ...w, formatted: formatField("default", value, w, live).text } : w;
    }
    case "readout": {
      const raw = env.readouts[w.source.kind + ":" + w.source.key];
      if (!raw || !Number.isFinite(Number(raw))) return w;
      const { text, unit } = formatNumber(w.format, Number(raw), { ...w, compact: false });
      return { ...w, formatted: text, unit };
    }
    case "vector": {
      const value = env[w.source.kind][w.source.key];
      const series = Array.isArray(value) ? value.slice(0, 128).filter(Number.isFinite) : [value];
      return { ...w, numbers: series.slice(0, 6).map(n => formatNumber("default", n).text) };
    }
    case "angleEditor": {
      const v = bound();
      if (!Array.isArray(v) || v.length !== 2 || !v.every(Number.isFinite) || !v.some(Boolean)) return w;
      const degrees = (Math.atan2(v[1], v[0]) * 180 / Math.PI + 360) % 360;
      return { ...w, formatted: decimal(Math.round(degrees * 100) % 36000 / 100, {places:2, compact:true}) };
    }
    case "channel": {
      const array = w.editable ? env.driven[w.key] ?? env.input[w.key] ?? env.config[w.key] : env.output[w.key] ?? env.input[w.key];
      const options = w.rgb && w.editable ? {compact:true, places:4} : {compact:w.editable};
      return { ...w, formatted: formatNumber("default", array?.[w.index], options).text };
    }
    case "weights":
      return { ...w, labels: weightLabels(w.inputs, bound(), env.active) };
    case "weight": {
      const value = w.wired ? env.driven[key]?.[w.name] : env.config[key][w.name] ?? 1;
      return { ...w, formatted: formatNumber("default", value, {compact:!w.wired}).text };
    }
    case "vectorEditor": {
      const values = bound();
      return { ...w, numbers: Array.isArray(values) ? values.map(n =>
        formatNumber("default", n, {compact:true, places:4, digits:8}).text) : [] };
    }
    case "number":
    case "slider":
    case "integer": {
      const profile = w.profile ?? (w.type === "integer" ? "integer" : "default");
      const live = Object.hasOwn(env.driven, key);
      const value = valueAt(bound(), w.path);
      if (typeof value === "boolean") return { ...w, profile };
      const { text, edit, unit } = formatField(profile, value, w, live);
      return { ...w, profile, formatted: text, editText: edit, unit: value == null ? w.unit : unit };
    }
    case "color": {
      if (!w.meterWidth) return w;
      const value = env[w.source.kind][w.source.key];
      return { ...w, face: instruments.colorFace(value, !w.hideHex, w.meterWidth, true) };
    }
    case "button":
    case "toggle":
      return { ...button(w, bound(), Object.hasOwn(env.driven, key)), binding: key };
    case "select": {
      const [strip, value] = w.index === undefined ? [w, bound()] : entry(w, bound() ?? []);
      return { ...select(strip, value, Object.hasOwn(env.driven, key)), binding: key };
    }
    case "directionEditor":
      return { ...dial(bound(), key, Object.hasOwn(env.driven, key)), binding: key };
    case "direction":
      return dial(env[w.source.kind][w.source.key]);
    case "plot": {
      const { kind, key } = w.source;
      return plot(env.plots[kind + ":" + key] ?? env[kind][key]);
    }
    default:
      return w;
  }
}
