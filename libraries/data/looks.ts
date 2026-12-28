import { any, boolean, dense, gp, input, number, optional, output, setting, struct, typeOf, type Kind, type Pull, type Table } from "@gemma/core";
import { cellEdit, clamp, kindOf, kindsOf, memo, node, played, playPress, rises, take } from "@gemma/core/internal.ts";
import { canvas, plate, type Pen } from "@gemma/ui";
import { isColor, isRecord } from "./records.ts";
import { cell } from "./sheet.ts";

const width = 278, pitch = 43, head = 50, pad = 161;
type Value = number | boolean | string | readonly number[];
interface Look { readonly values: Table<Value>; readonly colors: readonly string[] }
interface Slot extends Look { readonly id: number; readonly name: string }
type Bank = readonly Slot[];

function issue(values: unknown, shape?: Kind) {
  if (!isRecord(values) || !Object.keys(values).length) return "Connect a record";
  const fields = shape?.fields;
  for (const name of Object.keys(fields ?? {})) if (!Object.hasOwn(values, name)) return `Missing ${name}`;
  for (const [name, value] of Object.entries(values)) {
    if (value == null) return `Missing ${name}`;
    if (typeof value === "boolean" || typeof value === "string" || Number.isFinite(value)) continue;
    if (Array.isArray(value) && value.length > 0 && value.every(Number.isFinite)
      && !kindsOf(fields?.[name]).some(kind => kind.type === "array")) continue;
    return `Cannot store ${name}`;
  }
}

const colorsOf = memo((names: readonly string[]) => new Set(names));

function capture(values: unknown, shape?: Kind): Look | string {
  const wrong = issue(values, shape);
  if (wrong) return wrong;
  const record = values as Table<Value>, colors = Object.keys(record).filter(name => {
    const field = shape?.fields?.[name], kinds = kindsOf(field?.optional ?? field);
    return isColor(record[name]) && kinds.length > 0 && kinds.every(kind => kind.type === "color" || kind.name === "color");
  });
  return { values: record, colors };
}

function difference(slot: Look, live: Look) {
  const stored = colorsOf(slot.colors), current = colorsOf(live.colors), fields = kindOf("look")?.fields;
  for (const [key, value] of Object.entries(slot.values)) {
    const other = live.values[key];
    if (!Object.hasOwn(live.values, key) || typeof value !== typeof other || Array.isArray(value) &&
      (!Array.isArray(other) || value.length !== other.length || stored.has(key) !== current.has(key))) return key;
    const field = fields?.[key];
    if (field) try {
      take(field.optional ?? field, value, key);
    } catch {
      return key;
    }
  }
  return Object.keys(live.values).find(key => !Object.hasOwn(slot.values, key));
}

function marks(p: Pen, live: Look, slots: Bank) {
  const keys = Object.keys(live.values).slice(0, 6), span = (pad - 44) / keys.length;
  const parts = (value: Value) => typeof value === "number" ? [value] : Array.isArray(value) ? value.slice(0, 4) as number[] : [];
  const ranges = keys.map(key => {
    const values = [live, ...slots].flatMap(look => parts(look.values[key]));
    return [Math.min(0, ...values), Math.max(1, ...values)];
  });
  return (look: Look, y: number) => keys.forEach((key, i) => {
    const value = look.values[key], x = 36 + span * (i + 0.5), w = Math.min(42, span - 4);
    if (colorsOf(look.colors).has(key)) p.show(value, x - w / 2, y - 11, w, 22);
    else if (typeof value === "boolean") p.circle(x, y, 5, value ? "cable" : "faint");
    else if (typeof value === "string") p.show(value, x - w / 2, y - 12, w, 24, { size: 12, color: "bright" });
    else {
      const [low, high] = ranges[i], values = parts(value);
      values.forEach((part, k) => {
        const step = Math.min(11, w / values.length), at = x + step * (k - (values.length - 1) / 2);
        const level = y + 9 - 18 * ((part - low) / (high - low));
        p.rect(at - 1.5, y - 11, 3, 22, "hole");
        p.rect(at - step * 0.43, level - 2, step * 0.86, 4, { radius: 1, fill: "steel", lift: 1 });
      });
    }
  });
}

export default node({
  plays: true, name: "Looks", accent: "#9bd3a6",
  description: "Press + to store the live record. Drag Live onto a row to replace it. Click a pad or Live to recall it",
  tags: ["preset", "snapshot", "memory", "scene", "state", "save", "bank", "capture", "live", "slot", "recall"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round">
    <rect x="2" y="2.5" width="14" height="5" rx="1.5"/><rect x="2" y="10.5" width="14" height="5" rx="1.5"/><path d="M5 5h2m-2 8h6"/>
  </svg>`,
  settings: {
    slots: setting(any() as Kind<Bank>, [], "", { check(slots: Bank) {
      if (!Array.isArray(slots) || !slots.every(({ id, name, values, colors }) => Number.isSafeInteger(id) && id >= 0 &&
        typeof name === "string" && !issue(values) && Array.isArray(colors) && colors.every(key => typeof key === "string" && isColor(values[key]))) ||
        new Set(slots.map(slot => slot.id)).size !== slots.length) throw "Each look needs its own pad and a complete record";
    } }),
    landing: setting(number({ step: 1 }), -1),
  },
  inputs: {
    record: input(struct({}), null, "The live numbers, colors, vectors, switches and texts to store."),
    select: input(optional(number({ step: 1 })), null, "Change to a row number counted from 0 to recall it, or −1 for live."),
    next: input(optional(boolean()), false, "Each time this turns on, recall the next matching look, starting over after the last."),
  },
  outputs: () => ({ look: output(typeOf("record") ?? struct({}), "The chosen record, or the incoming record while live.") }),
  execute(given, last) {
    const { record, select } = given, slots = dense(given.slots), live = capture(record, kindOf("look"));
    const fits = (slot: Slot) => typeof live !== "string" && difference(slot, live) === undefined;
    const advance = rises(given, last, "next"), press = played();
    let chosen = last.chosen ?? -1;
    if (press !== undefined) chosen = press;
    else if (select != null && select !== last.select && (select === -1 || slots[select])) chosen = select === -1 ? -1 : slots[select].id;
    else if (advance) {
      const from = slots.findIndex(slot => slot.id === chosen);
      for (let i = 1; i <= slots.length; i++) {
        const slot = slots[(from + i) % slots.length];
        if (fits(slot)) {
          chosen = slot.id;
          break;
        }
      }
    }
    const slot = slots.find(slot => slot.id === chosen);
    const look = chosen === -1 ? typeof live === "string" ? null : record : slot && fits(slot) ? slot.values : null;
    return { chosen, look };
  },
  display({ record, slots: stored, landing }, { chosen = -1 }) {
    const slots = dense(stored), live = capture(record, kindOf("look")), count = slots.length;
    const height = Math.max(144, head + (count + 1) * pitch), face = gp.div().relative().size(width, height);
    const missing = chosen !== -1 && !slots.some(slot => slot.id === chosen);
    const to = ({ x, y }: Pull) => {
      const row = Math.floor((y - head) / pitch);
      return x >= 4 && x < width - 4 && row >= 0 && row <= count ? row : -1;
    };
    const store = (at: number) => {
      if (typeof live === "string" || at < 0) return;
      if (at < count) return slots.with(at, { ...slots[at], ...live });
      const id = slots.reduce((high, slot) => Math.max(high, slot.id), chosen) + 1;
      return [...slots, { ...live, id, name: "" }];
    };
    const panel = canvas(width, height, p => {
      p.rect(0, 0, width, height, "glass");
      const draw = typeof live === "string" ? undefined : marks(p, live, slots), green = "#89f4c3";
      p.rect(4, 4, width - 8, 38, { radius: 5, fill: chosen === -1 ? "#1d493c" : "#263338" });
      p.circle(19, 23, 5, { fill: chosen === -1 ? green : "#607775", glow: chosen === -1 ? 5 : 0 });
      if (typeof live === "string") {
        p.show(live, 33, 4, width - 43, 38, { color: record ? "fault" : "quiet", align: "start", size: 14 });
        p.rect(4, 4, width - 8, 38, { cursor: "pointer", onPress: playPress(-1) });
      } else {
        draw?.(live, 23);
        p.show(missing ? "Missing" : "Live", pad, 4, width - pad - 28, 38, { color: missing ? "fault" : chosen === -1 ? green : "quiet", size: 15 });
        for (const y of [18, 23, 28]) p.rect(width - 29, y, 14, 1.5, "quiet");
        p.rect(4, 4, width - 8, 38, { cursor: "grab", onDrag: {
          ...playPress(({ held, dx, dy }) => !held && Math.hypot(dx, dy) < 5 ? -1 : undefined),
          landing: pull => pull.held ? to(pull) : -1,
          slots: pull => pull.held ? undefined : store(to(pull)),
        } });
      }
      for (let i = 0; i <= count; i++) {
        const slot = slots[i], y = head + i * pitch, active = slot?.id === chosen, over = landing === i;
        const wrong = slot && typeof live !== "string" ? difference(slot, live) : undefined;
        const valid = slot && draw && wrong === undefined, color = active ? valid ? green : "fault" : "quiet";
        const end = slot ? pad : width - 4;
        p.rect(4, y, end - 4, 37, { radius: 5, fill: active ? valid ? "#1d493c" : "#4a2725" : slot ? ["#38464d", "#263036"] : "#20292d", lift: slot && !active ? 1 : 0 });
        if (!slot) {
          p.show("+", 31, y, end - 62, 37, { size: 22, color: draw ? "bright" : "faint" });
          if (draw) p.rect(4, y, end - 4, 37, { cursor: "pointer", onPress: { slots: () => store(i) } });
        } else {
          p.show(i, 4, y, 30, 37, { color, size: 14, cursor: "ns-resize", onDrag: {
            slots: ({ dy }) => slots.toSpliced(i, 1).toSpliced(clamp(i + Math.round(dy / pitch), 0, count - 1), 0, slot),
          } });
          if (valid) {
            draw(slot, y + 18);
            p.rect(34, y, pad - 34, 37, { cursor: "pointer", onPress: playPress(slot.id) });
          } else p.show(wrong === undefined ? "—" : `!  ${wrong}`, 34, y, pad - 40, 37, { color: "fault", size: 14 });
          p.rect(pad + 4, y + 1, width - pad - 35, 35, "paper");
          p.show("×", width - 31, y, 30, 37, { color: "quiet", size: 18, onPress: { slots: () => slots.toSpliced(i, 1) } });
        }
        if (over) p.rect(3, y - 1, width - 6, 39, { radius: 5, fill: "#89f4c324", stroke: green, width: 2 });
      }
    });
    face.child(panel);
    slots.forEach(({ name }, i) => {
      face.child(cell("slots", [pad + 6, head + i * pitch + 3, width - pad - 39, 31], name, { path: [i, "name"] }, { title: name || "✎", size: 13 })
        .onPress({ slots: pull => slots.with(i, { ...slots[i], name: cellEdit(pull).text }) }));
    });
    return plate(face.ports({ input: "record", output: "look", at: 23 / height }).ports({ input: "select", at: 0.5 }).ports({ input: "next", at: 1 - 24 / height }));
  },
});
