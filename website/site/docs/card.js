import { plates } from "./plate.js";

const SVG = "http://www.w3.org/2000/svg", drawn = new Set(["svg", "path", "text", "g", "circle", "use", "defs", "linearGradient", "stop"]), empty = new Set(["img", "input", "br", "hr", "wbr"]);
const kebab = name => name.replace(/[A-Z]/g, letter => "-" + letter.toLowerCase());
export const escaped = text => String(text).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/"/g, "&quot;");
export const el = (tag, attrs, ...children) => ({ tag, attrs: attrs ?? {}, children: children.flat(9).filter(child => child || child === 0 || child === "") });

export function html(node) {
  if (typeof node !== "object") return escaped(node);
  if (node.raw !== undefined) return node.raw;
  const { tag, attrs, children } = node;
  const told = Object.entries(attrs).filter(([key, value]) => key[0] !== "$" && value !== undefined && value !== false && value !== null).map(([key, value]) => value === true ? ` ${key}` : ` ${key}="${escaped(value)}"`).join("");
  return `<${tag}${told}>${empty.has(tag) ? "" : children.map(html).join("") + `</${tag}>`}`;
}

export function make(node) {
  if (typeof node !== "object") return document.createTextNode(node);
  const dom = drawn.has(node.tag) ? document.createElementNS(SVG, node.tag) : document.createElement(node.tag);
  for (const key in node.attrs) put(dom, key, node.attrs[key]);
  for (const child of node.children) dom.append(make(child));
  return dom;
}

function put(dom, key, value) {
  if (key === "$print") printed(dom, value);
  else if (key[0] === "$") dom[key] = value;
  else if (key === "style") dom.style.cssText = value ?? "";
  else if (value === undefined || value === null || value === false) dom.removeAttribute(key);
  else dom.setAttribute(key, value === true ? "" : value);
}

function printed(dom, { columns, rows, bytes }) {
  Object.assign(dom, { width: columns, height: rows });
  const image = new ImageData(columns, rows), { data } = image;
  for (let i = 0; i < data.length; i += 4) [data[i], data[i + 1], data[i + 2], data[i + 3]] = [bytes[i + 2], bytes[i + 1], bytes[i], bytes[i + 3]];
  dom.getContext("2d").putImageData(image, 0, 0);
}

export function patch(dom, old, next) {
  if (old === next) return dom;
  if (typeof old !== "object" || typeof next !== "object" || old.tag !== next.tag || old.attrs.key !== next.attrs.key) {
    if (typeof old !== "object" && typeof next !== "object") {
      if (old !== next) dom.data = next;
      return dom;
    }
    const made = make(next);
    dom.replaceWith(made);
    return made;
  }
  for (const key in old.attrs) if (!(key in next.attrs)) put(dom, key, undefined);
  for (const key in next.attrs) if (next.attrs[key] !== old.attrs[key]) put(dom, key, next.attrs[key]);
  const { length } = next.children;
  for (let i = 0; i < length; i++) {
    if (i < old.children.length) patch(dom.childNodes[i], old.children[i], next.children[i]);
    else dom.append(make(next.children[i]));
  }
  while (dom.childNodes.length > length) dom.lastChild.remove();
  return dom;
}

const flow = { Start: "flex-start", FlexStart: "flex-start", End: "flex-end", FlexEnd: "flex-end", Center: "center", SpaceBetween: "space-between", SpaceAround: "space-around", SpaceEvenly: "space-evenly", Stretch: "stretch", Baseline: "baseline" };
const faces = { "Noto Sans": "'Noto Sans', 'Adwaita Sans'", monospace: "'Cascadia Mono', monospace", "Cascadia Mono": "'Cascadia Mono', monospace" };
const cursors = { PointingHand: "pointer", Crosshair: "crosshair", OpenHand: "grab", ClosedHand: "grabbing", IBeam: "text", ResizeLeftRight: "ew-resize", ResizeUpDown: "ns-resize" };
const long = value => typeof value === "number" ? value + "px" : value;
const sides = (name, box, tail = "") => Object.entries(box).map(([side, value]) => `${name}${name && "-"}${side}${tail}:${long(value)}`);
const words = {
  color: value => `color:${value}`,
  font_size: value => `font-size:${long(value)}`,
  font_weight: value => `font-weight:${value}`,
  font_family: value => `font-family:${faces[value] ?? `'${value}'`}`,
  font_style: value => `font-style:${value.toLowerCase()}`,
  font_features: value => `font-feature-settings:${Object.entries(value).map(([name, on]) => `'${name}' ${on}`)}`,
  white_space: value => `white-space:${value.toLowerCase()}`,
  text_overflow: () => "text-overflow:ellipsis",
  text_align: value => `text-align:${value.toLowerCase()}`,
  line_height: value => `line-height:${long(value)}`,
  line_clamp: value => `display:-webkit-box;-webkit-box-orient:vertical;-webkit-line-clamp:${value}`,
};
const looks = {
  size: box => sides("", box),
  min_size: box => sides("min", box),
  max_size: box => sides("max", box),
  inset: box => sides("", box),
  padding: box => sides("padding", box),
  margin: box => sides("margin", box),
  gap: ({ width, height }) => [width !== undefined && `column-gap:${long(width)}`, height !== undefined && `row-gap:${long(height)}`].filter(Boolean),
  position: value => `position:${value.toLowerCase()}`,
  display: value => `display:${value.toLowerCase()}`,
  flex_direction: value => `flex-direction:${kebab(value).slice(1)}`,
  flex_wrap: value => `flex-wrap:${value === "NoWrap" ? "nowrap" : "wrap"}`,
  align_items: value => `align-items:${flow[value]}`,
  align_self: value => `align-self:${flow[value]}`,
  align_content: value => `align-content:${flow[value]}`,
  justify_content: value => `justify-content:${flow[value]}`,
  flex_grow: value => `flex-grow:${value}`,
  flex_shrink: value => `flex-shrink:${value}`,
  flex_basis: value => `flex-basis:${long(value)}`,
  aspect_ratio: value => `aspect-ratio:${value}`,
  corner_radii: box => Object.entries(box).map(([corner, value]) => `border-${corner.replace("_", "-")}-radius:${long(value)}`),
  border_widths: box => ["border-style:solid", "border-width:0", ...sides("border", box, "-width")],
  border_color: value => `border-color:${value}`,
  bg: value => `background:${value}`,
  opacity: value => `opacity:${value}`,
  overflow: box => Object.entries(box).map(([way, value]) => `overflow-${way}:${value === "Hidden" ? "clip" : value.toLowerCase()}`),
  text: text => Object.entries(text).map(([key, value]) => words[key]?.(value) ?? ""),
  mouse_cursor: value => `cursor:${cursors[value] ?? "default"}`,
};
export const strange = new Set();
const styles = new WeakMap();
export function css(style) {
  if (!style) return "";
  if (!styles.has(style)) styles.set(style, Object.entries(style).flatMap(([key, value]) => {
    if (!looks[key]) strange.add(key);
    return looks[key]?.(value) ?? [];
  }).join(";"));
  return styles.get(style);
}

export const fine = n => Math.round(n * 1000) / 1000;
const ground = fill => !fill ? "" : typeof fill === "string" ? `background:${fill};` : `background:linear-gradient(${fill.angle}deg,${fill.from},${fill.to});`;
const boxes = new WeakMap();
function box(command, sx, sy) {
  const known = boxes.get(command);
  if (known?.sx === sx && known.sy === sy) return known.node;
  const { x, y, width, height, radius = 0, fill, shadow, stroke, strokeWidth = 1 } = command, scale = Math.min(sx, sy);
  if (width <= 0 || height <= 0) return null;
  const node = el("i", { style: `left:${fine(x * sx)}px;top:${fine(y * sy)}px;width:${fine(width * sx)}px;height:${fine(height * sy)}px;${radius ? `border-radius:${fine(Math.min(radius * scale, width * sx / 2, height * sy / 2))}px;` : ""}${ground(fill)}`
    + (stroke && strokeWidth ? `border:${fine(strokeWidth * scale)}px solid ${stroke};` : "")
    + (shadow ? `box-shadow:${fine((shadow.x ?? 0) * sx)}px ${fine((shadow.y ?? 0) * sy)}px ${fine(2 * (shadow.blur ?? 0) * scale)}px ${shadow.color};` : "") });
  boxes.set(command, { sx, sy, node });
  return node;
}

function ellipsized(text, limit, wide) {
  if (wide(text) <= limit) return text;
  const letters = [...text];
  while (letters.length && wide(letters.join("").trimEnd() + "…") > limit) letters.pop();
  return letters.length ? letters.join("").trimEnd() + "…" : "";
}

const strokes = new WeakMap();
function stroke(command, sx, sy, measure) {
  const known = strokes.get(command);
  if (known?.sx === sx && known.sy === sy) return known.node;
  const scale = Math.min(sx, sy);
  let node;
  if (command.op === "path") {
    const { d, fill, stroke, strokeWidth = 1, round, nonzero } = command, bent = sx !== 1 || sy !== 1;
    node = el("path", {
      d, fill: fill ?? "none", stroke, "stroke-width": stroke && fine(strokeWidth * scale), "stroke-linecap": round && "round", "stroke-linejoin": round && "round", "fill-rule": nonzero ? undefined : "evenodd",
      transform: bent ? `scale(${fine(sx)} ${fine(sy)})` : undefined, "vector-effect": bent && stroke ? "non-scaling-stroke" : undefined,
    });
  } else {
    const { x, y, text, color, size = 13, maxWidth, bold, digits, align = "start" } = command, line = String(text).replace(/[\r\n]/g, " ");
    const shown = maxWidth && measure ? ellipsized(line, maxWidth * sx, text => measure(text, size * scale, bold)) : line;
    node = el("text", { x: fine(x * sx), y: fine(y * sy), fill: color ?? "currentColor", "font-size": fine(size * scale), "font-weight": bold ? 700 : undefined, "text-anchor": align === "start" ? undefined : align, class: digits && "digits" }, shown);
  }
  strokes.set(command, { sx, sy, node });
  return node;
}

function drawing(canvas, given, [sx, sy], measure) {
  const layers = [];
  let lines = null;
  canvas.commands.forEach(told => {
    const command = given(told);
    if (command.op === "rect") {
      const node = box(command, sx, sy);
      if (node) layers.push(node);
      lines = null;
      return;
    }
    if (!lines) layers.push(lines = el("svg", { "aria-hidden": "true" }));
    lines.children.push(stroke(command, sx, sy, measure));
  });
  return el("b", { class: "drawing" }, layers);
}

const share = (text, whole) => text === undefined ? whole : typeof text === "number" ? text : text.endsWith("%") ? whole * parseFloat(text) / 100 : text.endsWith("px") ? parseFloat(text) : whole;

const inks = new Map();
export function inked(markup, color) {
  const key = color + markup;
  if (!inks.has(key)) inks.set(key, "data:image/svg+xml," + encodeURIComponent(markup.trim().replace(/^<svg(?![^>]*xmlns=)/, `<svg xmlns="http://www.w3.org/2000/svg"`).replace(/^<svg/, `<svg color="${color}"`)));
  return inks.get(key);
}

const flag = ({ name, icon, color, ink, lost, arrow }) => el("span", { class: "sign", "data-lost": lost ? "" : undefined, style: `background:${color};color:${ink}` },
  el("i", null, icon ? el("img", { alt: "", src: inked(icon, "#14161b") }) : "?"), el("b", null, name), el("img", { alt: "", src: inked(arrow, ink) }));

export function painter({ measure, cap, parts = {}, prints = {}, stills, stretched = new Map() } = {}) {
  const given = part => typeof part === "number" ? parts[part] : part;
  const sheets = new Map();
  const print = ({ pixels, columns, rows }) => {
    if (!prints[pixels]) return null;
    if (stills) return el("img", { class: "still-print", alt: "", loading: "lazy", width: columns, height: rows, src: stills({ columns, rows, bytes: prints[pixels] }) });
    if (sheets.get(pixels)?.bytes !== prints[pixels]) sheets.set(pixels, { columns, rows, bytes: prints[pixels] });
    return el("canvas", { "aria-hidden": "true", $print: sheets.get(pixels) });
  };
  const picture = image => image.markup ? el("img", { alt: "", src: inked(image.markup, "#f1f4fa") }) : print(image);

  function element(part, room, at, held, root) {
    const style = given(part.style), size = style?.size, own = [share(size?.width, room[0]), share(size?.height, room[1])];
    const inset = style?.position === "Absolute" ? style.inset ?? {} : {};
    for (const [way, side, from, to] of [[0, "width", "left", "right"], [1, "height", "top", "bottom"]])
      if ((size?.[side] ?? "auto") === "auto" && inset[from] !== undefined && inset[to] !== undefined) own[way] = room[way] - share(inset[from], room[way]) - share(inset[to], room[way]);
    const { canvas } = part, seen = stretched.get(held.id + at);
    const [wide, high] = seen ?? own;
    const locked = held.locked(part);
    const text = part.text === undefined ? null : held.writing?.(part, at) ?? part.text;
    return el("span", {
      style: (root && !size?.width ? "width:100%;" : "") + (root && !size?.height ? "height:100%;" : "") + css(style) + (locked ? ";cursor:default" : ""),
      class: "part", "data-at": at, "data-canvas": canvas ? "" : undefined, "data-live": !locked && (part.press || part.drag || part.edit || part.rightPress) ? "" : undefined, "data-free": !locked && part.drag?.type === "action" ? "" : undefined, $part: part, $held: held,
    },
    part.image && picture(given(part.image)),
    canvas && drawing(canvas, given, [wide / canvas.width, high / canvas.height], measure),
    text,
    held.sign && part.press?.type === "channel" && flag(held.sign),
    (part.children ?? []).map((child, i) => element(child, [wide, high], `${at}.${i}`, held)));
  }

  function blank(widget, item, held) {
    const inner = content(widget), [x, y, width, height] = item.at, style = `left:${x}px;top:${y}px;width:${width}px;height:${height}px`;
    if (inner.children) return el("div", { class: "widget", style }, inner.children.map((child, i) => blank(child, item.children[i], held)));
    const { canvas, text, children } = given(inner.root) ?? {};
    if (inner.type === "surface" && !canvas && !text && !children?.length) return el("div", { class: "widget", style });
    const key = inner.binding, named = key && !held.inputs.has(key);
    return el("div", { class: "widget", style }, el("span", { class: "unused" }, named ? inner.label ?? key[0].toUpperCase() + key.slice(1) : el("i")));
  }

  function field({ language = "text", page = {} }, value) {
    const code = !["text", "wgsl"].includes(language), { rows = 5, sheet, monospace, size, wrap = true, hint = "", shows = [] } = page;
    const lines = value.split(/\r?\n/), first = lines.findIndex(line => line.trim()), seen = first < 0 ? "" : lines.slice(first, first + rows).join("\n").replaceAll("\t", "  ") + (lines.length > first + rows ? "…" : "");
    if (code) return el("span", { class: "sheet strip" }, el("pre", { class: "mono" }, lines.map(line => line.trim()).find(Boolean) ?? "Edit code…"));
    const text = shows.length ? shows.map(({ text, blank }) => blank ? el("span", { class: blank }, text) : text) : seen || el("em", null, hint);
    const body = el("span", { class: sheet ? "sheet" : "sheet boxed" },
      Array.from({ length: rows }, (_, i) => el("i", { style: `top:${8 + 19 * (i + 1)}px` })),
      el("pre", { class: monospace ? "mono" : undefined, style: (size ? `font-size:${size}px;` : "") + (wrap ? "" : "white-space:pre;") }, text));
    return sheet ? [el("b", { class: "sheet under" }), el("b", { class: "sheet under" }), body] : body;
  }

  const plate = plates({ given, picture, field, flag, measure });
  function widget(shown, item, at, held) {
    if (item.unused) return blank(shown, item, held);
    if (item.made) return plate.piece(given(shown.root), item.made, at + ":", held);
    const inner = content(shown), [x, y, width, height] = item.at, style = `left:${fine(x)}px;top:${fine(y)}px;width:${fine(width)}px;height:${fine(height)}px`;
    if (inner.children) return el("div", { class: "widget", "data-path": at, style }, inner.children.map((child, i) => widget(child, item.children[i], `${at}/${i}`, held)));
    if (inner.type === "surface") return el("div", { class: "widget slot", "data-path": at, style }, element(given(inner.root), [width, height], at + ":", held, true));
    return el("div", { class: "widget", "data-path": at, "data-field": inner.binding, style }, field(inner, String(held.values[inner.binding] ?? "")));
  }

  function panel({ size: [width, height], lines, titles, pieces, names, print: [top, high, font] }, desk) {
    const at = ([x, y, wide, high]) => `left:${fine(x)}px;top:${fine(y)}px;width:${fine(wide)}px;height:${fine(high)}px`;
    return el("div", { class: "node panel", style: `width:${width}px;height:${height}px` },
      el("i", { class: "plate" }), el("i", { class: "plate" }), el("i", { class: "plate" }),
      el("svg", { class: "scores", viewBox: `0 0 ${width} ${height}`, "aria-hidden": "true" }, el("path", { d: lines }), el("path", { d: lines })),
      titles.map(({ zone, name, at: place, size }) => el("strong", { class: "zone", "data-zone": zone, style: `${at(place)};font-size:${size}px` }, name)),
      pieces.map(({ node, key, at: place, head, made }, i) => {
        const display = desk.displays[node], held = holding(node, Object.keys(desk.interfaces[node].inputs), display, { ...desk.interfaces[node].config, ...desk.node(node).config }, { sign: desk.sign(node), grown: made?.scale ?? 1 });
        return el("div", { class: "piece", "data-node": node, "data-piece": i, style: at(place), $held: held },
          el("strong", { style: `top:${top}px;height:${high}px;font-size:${font}px;line-height:${high}px` }, names[i]),
          el("div", { class: "made", style: `top:${head}px` }, made ? el("div", { style: `position:relative;width:${fine(made.size[0])}px;height:${fine(made.size[1])}px;zoom:${fine(made.scale)}` }, widget(display.faces[made.face].widget, made.item, "~" + key, held)) : el("span", { class: "unused" }, el("i"))));
      }));
  }

  function holding(id, inputs, display, config, more) {
    const driven = display?.driven ?? {};
    return { ...more, id, values: { ...config, ...driven }, inputs: new Set(inputs), locked: part => !!part.locked || boundTo(part).some(key => key in driven) };
  }

  return Object.assign(card, { panel });

  function card({ id = "", layout, display, facts, wires = {}, inside = {}, fault, stale, sign, held: more = {} }) {
    const [width, height] = layout.size, held = holding(id, layout.inputs.map(({ name }) => name), display, more.config, { ...more, sign });
    const jack = input => port => {
      const name = (input ? ">" : "<") + port.name, joined = wires[name], through = inside[name];
      if (port.hidden && !joined && !through) return null;
      return el("span", { class: "jack", "data-port": port.name, "data-toward": port.toward, "data-side": input ? "input" : "output", "data-role": port.spare ? "spare" : input ? port.unused && !joined ? "closed" : port.role : "output", style: `left:${fine(port.at[0])}px;top:${fine(port.at[1])}px${port.bare || port.hidden ? ";background:none;box-shadow:none" : ""}`, $held: held },
        port.unused && !joined && cap && drawing(cap, given, [28 / cap.width, 28 / cap.height], measure),
        port.spare && !joined && el("svg", { viewBox: "0 0 20 20" }, el("path", { d: "M6.5 10h7M10 6.5v7", stroke: "#a1a9b9", "stroke-width": 1.6, "stroke-linecap": "round" })),
        joined && plug(input, joined), through && plug(!input, through));
    };
    if (layout.root) return plate.card({ id, layout, display, facts, fault, stale, held, jacks: [layout.inputs.map(jack(true)), layout.outputs.map(jack(false))] });
    const [left] = layout.inner, icon = facts?.icon?.trim();
    const long = ({ input, index }) => display?.counts?.[input ? 0 : 1]?.[layout[input ? "inputs" : "outputs"][index]?.name];
    return el("div", { class: "node", style: `width:${width}px;height:${fine(height)}px`, "data-node": id || undefined, "data-fault": fault ? "" : undefined, $held: held },
      el("i", { class: "plate" }), el("i", { class: "plate" }), el("i", { class: "plate" }),
      layout.rails.map((rail, i) => el("i", { class: "groove", style: `${i ? "right" : "left"}:${rail - 0.5}px` })),
      el("div", { class: "head" },
        el("span", { class: "tile", style: `left:${layout.hubs[0]}px` }, icon && el("img", { alt: "", src: inked(icon, "#" + (facts.accent ?? 0xffffff).toString(16).padStart(6, "0")) })),
        el("strong", { style: `left:${left}px;right:${layout.hubs[1] + 20.5}px`, title: layout.title === layout.whole ? undefined : layout.whole }, layout.title),
        fault ? el("button", { class: "badge", type: "button", style: `right:${layout.hubs[1]}px`, "aria-label": "What is wrong" }, "!") : stale ? el("span", { class: "badge late", style: `right:${layout.hubs[1]}px`, title: "The node keeps the last code that worked." }, "?") : el("i", { class: "grip", style: `right:${layout.hubs[1]}px` })),
      layout.window && el("i", { class: "window", style: ["left", "top", "width", "height"].map((side, i) => `${side}:${fine(layout.window[i])}px`).join(";") }),
      (display?.widgets ?? []).map((shown, i) => layout.widgets[i] && widget(shown, layout.widgets[i], String(i), held)),
      layout.legends.map(({ input, index, lines, at: [x, y, w, h] }) => {
        const port = layout[input ? "inputs" : "outputs"][index];
        return el("span", { class: "legend", "data-port": port?.name, "data-side": input ? "input" : "output", style: `left:${fine(x)}px;top:${fine(y)}px;width:${w}px;height:${h}px`, $held: held }, lines.map(line => el("span", null, line)),
          long({ input, index }) !== undefined && el("span", { class: "tally", style: `${input ? "left" : "right"}:${fine(w / 2 + 11)}px` }, el("i"), long({ input, index })));
      }),
      layout.inputs.map(jack(true)), layout.outputs.map(jack(false)));
  };
}

export const content = widget => widget.type === "ports" ? content(widget.widget) : widget;
export const boundTo = ({ press, drag, edit }) => [press?.binding, drag?.binding, edit?.binding].filter(key => key !== undefined);

export function plug(input, angles) {
  const turned = angle => ({ transform: `rotate(${fine(angle * 180 / Math.PI)})` });
  return el("svg", { class: "plug", viewBox: "-50 -50 100 100" },
    angles.map(angle => el("use", { href: input ? "#boot-input" : "#boot-output", ...turned(angle) })),
    el("use", { href: "#cap" }), el("use", { href: "#mark", ...turned(angles[0] + (input ? Math.PI : 0)) }));
}
