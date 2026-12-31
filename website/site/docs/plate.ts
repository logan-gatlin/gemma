import type { Gradient, Paint } from "../../../libraries/core/index.ts";
import type { Area, Box, Canvas, CardInfo, Display, Field, Held, Label, Layout, Part, Path, Picture, Rect, Ref, Shade, Sign, Style } from "./engine/view.js";
import type { Tag } from "./card.js";

interface Brushes {
  given<T>(value: Ref<T>): T;
  picture(image: Picture): Tag | null;
  field(field: Field, value: string): Tag | Tag[];
  flag(sign: Sign): Tag;
  measure?(text: string, size: number, bold?: boolean): number;
}
interface About { icon?: string; accent?: string; badge?: Tag | null; counts?: Display["counts"]; whole?: string }
interface Draw { id: string; mounted?: boolean; layout: Layout; display: Display; facts?: CardInfo; fault?: string; stale?: boolean; held: Held; jacks: (Tag | null)[][] }
type Definitions = Map<string, Tag>;
import { css, el, fine, inked } from "./card.js";

const spot = ([x, y, width, height]: Area) => `position:absolute;left:${fine(x)}px;top:${fine(y)}px;width:${fine(width)}px;height:${fine(height)}px;`;
const ground = (fill: Paint) => typeof fill === "string" ? fill : `linear-gradient(${fill.angle}deg,${fill.from},${fill.to}) border-box`;
const shade = ({ color, offset: { x, y }, blur_radius: blur, spread_radius: spread = 0, inset }: Shade) => `${inset ? "inset " : ""}${fine(x)}px ${fine(y)}px ${fine(2 * blur)}px ${fine(spread)}px ${color}`;
const families: Record<string, string> = { title: "Noto Sans" };
const known = new WeakMap<Style, string>();
function look(style?: Style, mounted?: boolean) {
  if (!style) return "";
  if (mounted && style.box_shadow?.length) {
    const box_shadow = style.box_shadow.map(s => ({ ...s, offset: { x: s.offset.x * 0.55, y: s.offset.y * 0.55 }, blur_radius: s.blur_radius * 0.55 }));
    style = { ...style, box_shadow };
  }
  if (!known.has(style)) {
    const { bg, box_shadow: shades, text: { font_family: family, white_space, line_height, ...text } = {}, corner_radii, border_widths, border_color, opacity, overflow, mouse_cursor } = style;
    const told = { text: { ...text, ...family && { font_family: families[family] ?? family } }, corner_radii, border_widths, border_color, opacity, overflow, mouse_cursor };
    known.set(style, [css(Object.fromEntries(Object.entries(told).filter(([, value]) => value !== undefined))), bg !== undefined && `background:${ground(bg)}`, shades?.length && `box-shadow:${shades.map(shade)}`].filter(Boolean).join(";") + ";");
  }
  return known.get(style)!;
}

const named = ({ from, to, angle }: Gradient) => "ramp" + [from, to, fine(angle)].join("").replace(/[^\w]/g, "-");
function paint(fill: Paint | undefined, defs: Definitions) {
  if (!fill || typeof fill === "string") return fill;
  const id = named(fill), turn = fill.angle * Math.PI / 180, [x, y] = [Math.sin(turn) / 2, -Math.cos(turn) / 2];
  defs.set(id, el("linearGradient", { id, x1: fine(0.5 - x), y1: fine(0.5 - y), x2: fine(0.5 + x), y2: fine(0.5 + y) }, el("stop", { "stop-color": fill.from }), el("stop", { offset: 1, "stop-color": fill.to })));
  return `url(#${id})`;
}

function cut(text: string, room: number, wide: (text: string) => number) {
  if (wide(text) <= room) return text;
  const letters = [...text];
  while (letters.length && wide(letters.join("").trimEnd() + "…") > room) letters.pop();
  return letters.length ? letters.join("").trimEnd() + "…" : "";
}

const cursors = (part: Part) => part.drag ? "grab" : part.press ? "pointer" : part.edit ? part.edit.rules ? "ew-resize" : "text" : "";

export function plates({ given, picture, field, flag, measure }: Brushes) {
  function rect({ x, y, width, height, radius = 0, fill, shadow, stroke, strokeWidth = 1 }: Rect, sx: number, sy: number) {
    const scale = Math.min(sx, sy);
    if (width <= 0 || height <= 0) return null;
    return el("i", { style: spot([x * sx, y * sy, width * sx, height * sy]) + (radius ? `border-radius:${fine(Math.min(radius * scale, width * sx / 2, height * sy / 2))}px;` : "") + (fill ? `background:${ground(fill)};` : "")
      + (stroke && strokeWidth ? `border:${fine(strokeWidth * scale)}px solid ${stroke};` : "") + (shadow ? `box-shadow:${shade({ color: shadow.color, offset: { x: (shadow.x ?? 0) * sx, y: (shadow.y ?? 0) * sy }, blur_radius: shadow.blur * scale })};` : "") });
  }

  function path({ d, fill, stroke, strokeWidth = 1, round, nonzero }: Path, sx: number, sy: number, defs: Definitions) {
    const bent = sx !== 1 || sy !== 1, line = round && "round";
    return el("path", {
      d, fill: paint(fill, defs) ?? "none", stroke: paint(stroke, defs), "stroke-width": stroke && fine(strokeWidth * Math.min(sx, sy)), "stroke-linecap": line, "stroke-linejoin": line, "fill-rule": nonzero ? undefined : "evenodd",
      transform: bent ? `scale(${fine(sx)} ${fine(sy)})` : undefined, "vector-effect": bent && stroke ? "non-scaling-stroke" : undefined,
    });
  }

  function words({ x, y, text, color, size = 13, maxWidth, bold, digits, code, weight, align = "start" }: Label, sx: number, sy: number) {
    const large = size * Math.min(sx, sy), line = String(text).replace(/[\r\n]/g, " ");
    const wide = (text: string) => code ? 0.586 * large * [...text].length : measure!(text, large, bold);
    return el("text", {
      x: fine(x * sx), y: fine(y * sy), fill: color ?? "currentColor", "font-size": fine(large), "font-weight": bold ? 700 : weight, "font-family": code ? "'Cascadia Mono', monospace" : undefined,
      "text-anchor": align === "start" ? undefined : align, class: digits ? "digits" : undefined,
    }, maxWidth ? cut(line, maxWidth * sx, wide) : line);
  }

  const drawn = new WeakMap<Canvas, { width: number; height: number; node: Tag }>();
  function drawing(canvas: Canvas, [width, height]: number[]) {
    const last = drawn.get(canvas);
    if (last?.width === width && last.height === height) return last.node;
    const [sx, sy] = [width / canvas.width, height / canvas.height], layers = [], defs: Definitions = new Map();
    let lines = null;
    for (const told of canvas.commands) {
      const command = given(told);
      if (command.op === "rect") {
        layers.push(rect(command, sx, sy));
        lines = null;
        continue;
      }
      if (!lines) layers.push(lines = el("svg", { "aria-hidden": "true" }));
      lines.children.push(command.op === "path" ? path(command, sx, sy, defs) : words(command, sx, sy));
    }
    if (defs.size) layers.unshift(el("svg", { "aria-hidden": "true" }, el("defs", null, [...defs.values()])));
    const [x, y, wide, high, radius] = canvas.clip ?? [], node = el("b", { class: "drawing", style: canvas.clip ? `clip-path:inset(${[y * sy, width - (x + wide) * sx, height - (y + high) * sy, x * sx].map(side => fine(side) + "px").join(" ")} round ${fine(radius * Math.min(sx, sy))}px)` : undefined }, layers);
    drawn.set(canvas, { width, height, node });
    return node;
  }

  function hand(part: Part, [, , width, height]: Area, held: Held) {
    const acts = [part.press, part.drag, part.rightPress], area = part.block ?? acts.find(act => act?.area)?.area;
    const { at: [x, y] = [0, 0], size: [wide, high] = [width, height], d, reach = 0, filled } = area ?? {};
    const shape = d ? el("svg", { width: wide, height: high }, el("path", { d, fill: filled ? "#0000" : "none", stroke: reach ? "#0000" : "none", "stroke-width": 2 * reach, "stroke-linecap": "round", "stroke-linejoin": "round" })) : null;
    const clip = !d && area && [y, wide - x - width, high - y - height, x];
    return el("span", { class: "part hand", "data-live": "", "data-free": part.drag ? "" : undefined, "data-shaped": d ? "" : undefined, $part: part, $held: held, style: spot(d ? [0, 0, wide, high] : [-x, -y, wide, high]) + `cursor:${cursors(part)};` + (clip ? `clip-path:inset(${clip.map(side => fine(side) + "px").join(" ")});` : "") }, shape);
  }

  function shown({ shows, children = [] }: Part, box: Box, at: string, held: Held, about: About) {
    if (!shows) return;
    const line = ([text, place]: [string, Area]) => el("span", { class: "line", style: spot(place) + `line-height:${fine(place[3])}px` }, text);
    if (shows.what === "icon") return about.icon && el("img", { alt: "", src: inked(about.icon, about.accent!) });
    if (shows.what === "title") return (box.lines ?? []).map(line);
    if (shows.what === "state") return about.badge ?? inside(children, box, at, held, about);
    const count = about.counts?.[shows.input ? 0 : 1]?.[shows.port!];
    return [(box.lines ?? []).map(line), count !== undefined && el("span", { class: "tally", style: `${shows.input ? "left" : "right"}:${fine(box.at[2] / 2 + 11)}px` }, el("i"), count)];
  }

  const inside = (children: Ref<Part>[], box: Box, at: string, held: Held, about: About) => children.map((child, i) => box.children?.[i] && part(child, box.children[i], `${at}.${i}`, held, about));

  function part(node: Ref<Part>, box: Box, at: string, held: Held, about: About, mounted?: boolean): Tag {
    const told = given(node);
    const { canvas, text, image, words, press, drag, rightPress, edit, shows, children = [] } = told, locked = held.locked(told);
    const control: Part = locked ? { locked, block: told.block, rightPress } : told;
    const hands = control.block || [control.press, control.drag, rightPress].some(act => act?.type === "hand" && act.area);
    if (control.block || [control.press, control.drag, rightPress].some(act => act?.area?.d)) return hand(control, box.at, held);
    const live = !hands && !!(locked || press || drag || rightPress || edit), [, , width, height] = box.at;
    return el("span", {
      class: "part", "data-at": at, "data-live": live ? "" : undefined, "data-free": live && ["action", "hand"].includes(drag?.type ?? "") ? "" : undefined, $part: control, $held: held, title: shows?.what === "title" ? about.whole : undefined,
      style: spot(box.at) + look(given(told.style), mounted) + (live ? `cursor:${cursors(told)};` : ""),
    },
    image && picture(given(image)),
    canvas && drawing(canvas, [width, height]),
    held.sign && press?.type === "channel" && flag(held.sign),
    words && el("div", { class: "widget", "data-field": words.binding, style: spot([0, 0, width, height]) }, field(words, String(held.values[words.binding] ?? ""))),
    text !== undefined && box.text && el("span", { class: "line", "data-single": box.single ? "" : undefined, style: spot(box.text) + (box.single ? `line-height:${fine(box.text[3])}px` : "") }, text),
    hands && hand(control, box.at, held),
    shows ? shown(told, box, at, held, about) : inside(children, box, at, held, about));
  }

  function card({ id, mounted, layout, display, facts = {}, fault, stale, held, jacks }: Draw, mount?: (id: string) => Tag | undefined) {
    const { root, face } = display.card, [width, height] = layout.size, faces = new Map<string, Ref<Part>>();
    const badge = fault ? el("button", { class: "badge", type: "button", "aria-label": "What is wrong" }, "!") : stale ? el("span", { class: "badge late", title: "The node keeps the last code that worked." }, "?") : undefined;
    const about = { icon: facts.icon?.trim(), accent: "#" + (facts.accent ?? 0xffffff).toString(16).padStart(6, "0"), badge, counts: display.counts, whole: layout.title === layout.whole ? undefined : layout.whole };
    if (face != null) (given(face).children ?? []).forEach((child, i) => faces.set(`~.${i}`, child));
    return el("div", { class: "node own", style: `width:${fine(width)}px;height:${fine(height)}px`, "data-node": id || undefined, "data-fault": fault ? "" : undefined, $held: held },
      el("div", { class: "slot own", style: spot(layout.root!.at) }, part(given(root), { ...layout.root!, at: [0, 0, layout.root!.at[2], layout.root!.at[3]] }, "0:", held, about, mounted)),
      layout.pieces.map(({ path, at, made }) => el("div", { class: "slot own", "data-path": "0", style: spot(at) }, part(faces.get(path)!, { ...made, at: [0, 0, made.at[2], made.at[3]] }, "0:" + path, held, about))),
      jacks,
      layout.lining && drawing(layout.lining, layout.size),
      layout.mounts?.map(({ id, at, scale, hidden }) => !hidden && el("div", { class: "mounted", "data-scale": scale, style: spot([at[0], at[1], at[2] / scale, at[3] / scale]) + `transform:scale(${scale});transform-origin:0 0` }, mount?.(id))),
      layout.clips && drawing(layout.clips, layout.size));
  }

  return { card, drawing };
}
