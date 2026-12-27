import type { Config } from "../../../src/types.ts";
import type { Angles, Canvas, CardInfo, Display, Field, Held, Layout, PanelDesk, PanelView, Part, Picture, Port, Print, Ref, Sign } from "./engine/view.js";

type Attribute = string | number | boolean | null | undefined | Print | Part | Held;
type Attributes = Record<string, Attribute>;
type Child = Tag | string | number;
export type Content = Child | false | null | undefined | Content[];
export interface Tag { tag: string; attrs: Attributes; children: Child[] }
interface Draw {
  id?: string; layout: Layout; display?: Display; facts?: CardInfo; wires?: Angles; inside?: Angles;
  fault?: string; stale?: boolean; sign?: Sign; held?: { config?: Config };
}
interface Options {
  measure?(text: string, size: number, bold?: boolean): number;
  cap?: Canvas; parts?: Record<number, unknown>; prints?: Record<number, Uint8Array>;
  stills?(print: Print): string;
}
import { plates } from "./plate.js";

const SVG = "http://www.w3.org/2000/svg", drawn = new Set(["svg", "path", "text", "g", "circle", "use", "defs", "linearGradient", "stop"]), empty = new Set(["img", "input", "br", "hr", "wbr"]);
const kebab = (name: string) => name.replace(/[A-Z]/g, letter => "-" + letter.toLowerCase());
export const escaped = (text: unknown) => String(text).replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/"/g, "&quot;");
export const el = (tag: string, attrs?: Attributes | null, ...children: Content[]): Tag => ({ tag, attrs: attrs ?? {}, children: children.flat(9).filter((child): child is Child => !!child || child === 0 || child === "") });

export function html(node: Child | { raw: string }): string {
  if (typeof node !== "object") return escaped(node);
  if ("raw" in node) return node.raw;
  const { tag, attrs, children } = node;
  const told = Object.entries(attrs).filter(([key, value]) => key[0] !== "$" && value !== undefined && value !== false && value !== null).map(([key, value]) => value === true ? ` ${key}` : ` ${key}="${escaped(value)}"`).join("");
  return `<${tag}${told}>${empty.has(tag) ? "" : children.map(html).join("") + `</${tag}>`}`;
}

export function make(node: Tag): HTMLElement | SVGElement;
export function make(node: Child): HTMLElement | SVGElement | Text;
export function make(node: Child) {
  if (typeof node !== "object") return document.createTextNode(String(node));
  const dom = drawn.has(node.tag) ? document.createElementNS(SVG, node.tag) : document.createElement(node.tag);
  for (const key in node.attrs) put(dom, key, node.attrs[key]);
  for (const child of node.children) dom.append(make(child));
  return dom;
}

function put(dom: HTMLElement | SVGElement, key: string, value: Attribute) {
  if (key === "$print" && dom instanceof HTMLCanvasElement && value && typeof value === "object" && "bytes" in value) printed(dom, value);
  else if (key[0] === "$") Reflect.set(dom, key, value);
  else if (key === "style") dom.style.cssText = String(value ?? "");
  else if (value === undefined || value === null || value === false) dom.removeAttribute(key);
  else dom.setAttribute(key, value === true ? "" : String(value));
}

function printed(dom: HTMLCanvasElement, { columns, rows, bytes }: Print) {
  Object.assign(dom, { width: columns, height: rows });
  const image = new ImageData(columns, rows), { data } = image;
  for (let i = 0; i < data.length; i += 4) [data[i], data[i + 1], data[i + 2], data[i + 3]] = [bytes[i + 2], bytes[i + 1], bytes[i], bytes[i + 3]];
  dom.getContext("2d")!.putImageData(image, 0, 0);
}

export function patch(dom: Element, old: Tag, next: Tag): Element;
export function patch(dom: ChildNode, old: Child, next: Child): ChildNode;
export function patch(dom: ChildNode, old: Child, next: Child): ChildNode {
  if (old === next) return dom;
  if (typeof old !== "object" || typeof next !== "object" || old.tag !== next.tag || old.attrs.key !== next.attrs.key) {
    if (typeof old !== "object" && typeof next !== "object") {
      if (old !== next) dom.nodeValue = String(next);
      return dom;
    }
    const made = make(next);
    dom.replaceWith(made);
    return made;
  }
  if (!(dom instanceof HTMLElement || dom instanceof SVGElement)) return dom;
  for (const key in old.attrs) if (!(key in next.attrs)) put(dom, key, undefined);
  for (const key in next.attrs) if (next.attrs[key] !== old.attrs[key]) put(dom, key, next.attrs[key]);
  const { length } = next.children;
  for (let i = 0; i < length; i++) {
    if (i < old.children.length) patch(dom.childNodes[i], old.children[i], next.children[i]);
    else dom.append(make(next.children[i]));
  }
  while (dom.childNodes.length > length) dom.lastChild!.remove();
  return dom;
}

const flow: Record<string, string> = { Start: "flex-start", FlexStart: "flex-start", End: "flex-end", FlexEnd: "flex-end", Center: "center", SpaceBetween: "space-between", SpaceAround: "space-around", SpaceEvenly: "space-evenly", Stretch: "stretch", Baseline: "baseline" };
const faces: Record<string, string> = { "Noto Sans": "'Noto Sans', 'Adwaita Sans'", monospace: "'Cascadia Mono', monospace", "Cascadia Mono": "'Cascadia Mono', monospace" };
const cursors: Record<string, string> = { PointingHand: "pointer", Crosshair: "crosshair", OpenHand: "grab", ClosedHand: "grabbing", IBeam: "text", ResizeLeftRight: "ew-resize", ResizeUpDown: "ns-resize" };
const long = (value: unknown) => typeof value === "number" ? value + "px" : value;
const sides = (name: string, box: Property, tail = "") => Object.entries(box).map(([side, value]) => `${name}${name && "-"}${side}${tail}:${long(value)}`);
type Property = string | number | Record<string, string | number>;
const words: Record<string, (value: Property) => string> = {
  color: value => `color:${value}`,
  font_size: value => `font-size:${long(value)}`,
  font_weight: value => `font-weight:${value}`,
  font_family: value => `font-family:${faces[String(value)] ?? `'${value}'`}`,
  font_style: value => `font-style:${String(value).toLowerCase()}`,
  font_features: value => `font-feature-settings:${Object.entries(value).map(([name, on]) => `'${name}' ${on}`)}`,
  white_space: value => `white-space:${String(value).toLowerCase()}`,
  text_overflow: () => "text-overflow:ellipsis",
  text_align: value => `text-align:${String(value).toLowerCase()}`,
  line_height: value => `line-height:${long(value)}`,
  line_clamp: value => `display:-webkit-box;-webkit-box-orient:vertical;-webkit-line-clamp:${value}`,
};
const looks: Record<string, (value: Property) => string | string[]> = {
  size: box => sides("", box),
  min_size: box => sides("min", box),
  max_size: box => sides("max", box),
  inset: box => sides("", box),
  padding: box => sides("padding", box),
  margin: box => sides("margin", box),
  gap: box => typeof box === "object" ? [box.width !== undefined && `column-gap:${long(box.width)}`, box.height !== undefined && `row-gap:${long(box.height)}`].filter(entry => entry !== false) : [],
  position: value => `position:${String(value).toLowerCase()}`,
  display: value => `display:${String(value).toLowerCase()}`,
  flex_direction: value => `flex-direction:${kebab(String(value)).slice(1)}`,
  flex_wrap: value => `flex-wrap:${value === "NoWrap" ? "nowrap" : "wrap"}`,
  align_items: value => `align-items:${flow[String(value)]}`,
  align_self: value => `align-self:${flow[String(value)]}`,
  align_content: value => `align-content:${flow[String(value)]}`,
  justify_content: value => `justify-content:${flow[String(value)]}`,
  flex_grow: value => `flex-grow:${value}`,
  flex_shrink: value => `flex-shrink:${value}`,
  flex_basis: value => `flex-basis:${long(value)}`,
  aspect_ratio: value => `aspect-ratio:${value}`,
  corner_radii: box => Object.entries(box).map(([corner, value]) => `border-${corner.replace("_", "-")}-radius:${long(value)}`),
  border_widths: box => ["border-style:solid", "border-width:0", ...sides("border", box, "-width")],
  border_color: value => `border-color:${value}`,
  bg: value => `background:${value}`,
  opacity: value => `opacity:${value}`,
  overflow: box => Object.entries(box).map(([way, value]) => `overflow-${way}:${value === "Hidden" ? "clip" : String(value).toLowerCase()}`),
  text: text => Object.entries(text).map(([key, value]) => words[key]?.(value) ?? ""),
  mouse_cursor: value => `cursor:${cursors[String(value)] ?? "default"}`,
};
export const strange = new Set<string>();
const styles = new WeakMap<object, string>();
export function css(style?: object) {
  if (!style) return "";
  if (!styles.has(style)) styles.set(style, Object.entries(style).flatMap(([key, value]) => {
    if (!looks[key]) strange.add(key);
    return looks[key]?.(value) ?? [];
  }).join(";"));
  return styles.get(style)!;
}

export const fine = (n: number) => Math.round(n * 1000) / 1000;
const inks = new Map<string, string>();
export function inked(markup: string, color: string) {
  const key = color + markup;
  if (!inks.has(key)) inks.set(key, "data:image/svg+xml," + encodeURIComponent(markup.trim().replace(/^<svg(?![^>]*xmlns=)/, `<svg xmlns="http://www.w3.org/2000/svg"`).replace(/^<svg/, `<svg color="${color}"`)));
  return inks.get(key)!;
}

const flag = ({ name, icon, color, ink, lost, arrow }: Sign) => el("span", { class: "sign", "data-lost": lost ? "" : undefined, style: `background:${color};color:${ink}` },
  el("i", null, icon ? el("img", { alt: "", src: inked(icon, "#14161b") }) : "?"), el("b", null, name), el("img", { alt: "", src: inked(arrow, ink) }));

export function painter({ measure, cap, parts = {}, prints = {}, stills }: Options = {}) {
  const given = <T>(part: Ref<T>): T => typeof part === "number" ? parts[part] as T : part;
  const sheets = new Map<number, Print>();
  const print = ({ pixels, columns, rows }: Picture) => {
    if (!prints[pixels]) return null;
    if (stills) return el("img", { class: "still-print", alt: "", loading: "lazy", width: columns, height: rows, src: stills({ columns, rows, bytes: prints[pixels] }) });
    if (sheets.get(pixels)?.bytes !== prints[pixels]) sheets.set(pixels, { columns, rows, bytes: prints[pixels] });
    return el("canvas", { "aria-hidden": "true", $print: sheets.get(pixels) });
  };
  const picture = (image: Picture) => image.markup ? el("img", { alt: "", src: inked(image.markup, "#f1f4fa") }) : print(image);

  function field({ language = "text", page = {} }: Field, value: string) {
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

  function panel({ size: [width, height], lines, titles, pieces, names, print: [top, high, font] }: PanelView, desk: PanelDesk) {
    const at = ([x, y, wide, high]: number[]) => `left:${fine(x)}px;top:${fine(y)}px;width:${fine(wide)}px;height:${fine(high)}px`;
    return el("div", { class: "node panel", style: `width:${width}px;height:${height}px` },
      el("i", { class: "plate" }), el("i", { class: "plate" }), el("i", { class: "plate" }),
      el("svg", { class: "scores", viewBox: `0 0 ${width} ${height}`, "aria-hidden": "true" }, el("path", { d: lines }), el("path", { d: lines })),
      titles.map(({ zone, name, at: place, size }) => el("strong", { class: "zone", "data-zone": zone, style: `${at(place)};font-size:${size}px` }, name)),
      pieces.map(({ node, key, at: place, head, made }, i) => {
        const display = desk.displays[node], held = holding(node, Object.keys(desk.interfaces[node].inputs), display, { ...desk.interfaces[node].config, ...desk.node(node).config }, { sign: desk.sign(node), grown: made?.scale ?? 1 });
        return el("div", { class: "piece", "data-node": node, "data-piece": i, style: at(place), $held: held },
          el("strong", { style: `top:${top}px;height:${high}px;font-size:${font}px;line-height:${high}px` }, names[i]),
          el("div", { class: "made", style: `top:${head}px` }, made ? el("div", { style: `position:relative;width:${fine(made.size[0])}px;height:${fine(made.size[1])}px;zoom:${fine(made.scale)}` }, plate.piece(given(display.faces[made.face].surface.root), made.item, "~" + key + ":", held)) : el("span", { class: "unused" }, el("i"))));
      }));
  }

  function holding(id: string, inputs: string[], display: Display | undefined, config: Config | undefined, more: { sign?: Sign; grown?: number }): Held {
    const driven = display?.driven ?? {};
    return { ...more, id, values: { ...config, ...driven }, inputs: new Set(inputs), locked: part => !!part.locked || boundTo(part).some(key => key in driven) };
  }

  return Object.assign(card, { panel });

  function card({ id = "", layout, display, facts, wires = {}, inside = {}, fault, stale, sign, held: more = {} }: Draw) {
    const [width, height] = layout.size, held = holding(id, layout.inputs.map(({ name }) => name), display, more.config, { ...more, sign });
    const jack = (input: boolean) => (port: Port) => {
      const name = (input ? ">" : "<") + port.name, joined = wires[name], through = inside[name];
      if (port.hidden && !joined && !through) return null;
      return el("span", { class: "jack", "data-port": port.name, "data-toward": port.toward, "data-side": input ? "input" : "output", "data-role": port.spare ? "spare" : input ? port.unused && !joined ? "closed" : port.role : "output", style: `left:${fine(port.at[0])}px;top:${fine(port.at[1])}px${port.bare || port.hidden ? ";background:none;box-shadow:none" : ""}`, $held: held },
        port.unused && !joined && cap && plate.drawing(cap, [28, 28]),
        port.spare && !joined && el("svg", { viewBox: "0 0 20 20" }, el("path", { d: "M6.5 10h7M10 6.5v7", stroke: "#a1a9b9", "stroke-width": 1.6, "stroke-linecap": "round" })),
        joined && plug(input, joined), through && plug(!input, through));
    };
    if (layout.root) return plate.card({ id, layout, display: display!, facts, fault, stale, held, jacks: [layout.inputs.map(jack(true)), layout.outputs.map(jack(false))] });
    const [left] = layout.inner, icon = facts?.icon?.trim();
    const long = ({ input, index }: { input: boolean; index: number }) => display?.counts?.[input ? 0 : 1]?.[layout[input ? "inputs" : "outputs"][index]?.name];
    return el("div", { class: "node", style: `width:${width}px;height:${fine(height)}px`, "data-node": id || undefined, "data-fault": fault ? "" : undefined, $held: held },
      el("i", { class: "plate" }), el("i", { class: "plate" }), el("i", { class: "plate" }),
      layout.rails.map((rail, i) => el("i", { class: "groove", style: `${i ? "right" : "left"}:${rail - 0.5}px` })),
      el("div", { class: "head" },
        el("span", { class: "tile", style: `left:${layout.hubs[0]}px` }, icon && el("img", { alt: "", src: inked(icon, "#" + (facts?.accent ?? 0xffffff).toString(16).padStart(6, "0")) })),
        el("strong", { style: `left:${left}px;right:${layout.hubs[1] + 20.5}px`, title: layout.title === layout.whole ? undefined : layout.whole }, layout.title),
        fault ? el("button", { class: "badge", type: "button", style: `right:${layout.hubs[1]}px`, "aria-label": "What is wrong" }, "!") : stale ? el("span", { class: "badge late", style: `right:${layout.hubs[1]}px`, title: "The node keeps the last code that worked." }, "?") : el("i", { class: "grip", style: `right:${layout.hubs[1]}px` })),
      layout.window && el("i", { class: "window", style: ["left", "top", "width", "height"].map((side, i) => `${side}:${fine(layout.window![i])}px`).join(";") }),
      layout.legends.map(({ input, index, lines, at: [x, y, w, h] }) => {
        const port = layout[input ? "inputs" : "outputs"][index];
        return el("span", { class: "legend", "data-port": port?.name, "data-side": input ? "input" : "output", style: `left:${fine(x)}px;top:${fine(y)}px;width:${w}px;height:${h}px`, $held: held }, lines.map(line => el("span", null, line)),
          long({ input, index }) !== undefined && el("span", { class: "tally", style: `${input ? "left" : "right"}:${fine(w / 2 + 11)}px` }, el("i"), long({ input, index })));
      }),
      layout.inputs.map(jack(true)), layout.outputs.map(jack(false)));
  };
}

export const boundTo = ({ press, drag, edit }: Part) => [press?.binding, drag?.binding, edit?.binding].filter(key => key !== undefined);

export function plug(input: boolean, angles: number[]) {
  const turned = (angle: number) => ({ transform: `rotate(${fine(angle * 180 / Math.PI)})` });
  return el("svg", { class: "plug", viewBox: "-50 -50 100 100" },
    angles.map(angle => el("use", { href: input ? "#boot-input" : "#boot-output", ...turned(angle) })),
    el("use", { href: "#cap" }), el("use", { href: "#mark", ...turned(angles[0] + (input ? Math.PI : 0)) }));
}
