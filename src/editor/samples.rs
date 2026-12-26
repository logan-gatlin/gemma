pub const NODES: &[(&str, &str)] = &[
    (
        "alarm",
        r#"export default {
    name: "Alarm",
    inputs: { duration: input(number(), 1), start: input(boolean(), false) },
    outputs: { ringing: boolean(), remaining: number() },
    execute: ({ duration, start }) => ({ ringing: start, remaining: duration }),
};"#,
    ),
    (
        "button",
        r#"export default {
    name: "Button",
    settings: { pressed: setting(boolean(), false) }, outputs: { pressed: boolean() },
    execute: ({ pressed }) => ({ pressed }),
    display: () => [ui.ports(ui.fixed(60, 60, gp.div().sizeFull().onPress(ui.hold("pressed"))), { output: "pressed" })],
};"#,
    ),
    (
        "clock",
        r#"export default {
    name: "Clock",
    outputs: { elapsed: number() },
    execute: () => ({ elapsed: performance.now() / 1000 }),
    display: () => [ui.field(gp.text(String(performance.now())))],
};"#,
    ),
    (
        "color",
        r##"export default {
    name: "Color",
    settings: { alpha: setting(boolean(), false) },
    inputs: { hue: input(number(), 30), saturation: input(number(), 1), brightness: input(number(), 1) },
    outputs: ({ alpha }) => ({ color: color(alpha ? 4 : 3) }),
    execute({ hue, saturation, brightness, alpha }) {
        if ([hue, saturation, brightness].includes(null)) return null;
        const color = [5, 3, 1].map(n => {
            const k = (n + hue / 60) % 6;
            return brightness * (1 - saturation * Math.max(0, Math.min(k, 4 - k, 1)));
        });
        return { color: alpha ? [...color, 1] : color };
    },
    display({ outputs }) {
        const code = instruments.colorHex(outputs.color)?.toUpperCase() ?? "";
        return [ui.field(gp.text(code).edit("hue", { text: code })), ui.number("hue"), ui.number("saturation"), ui.number("brightness")];
    },
    description: "A color that you pick",
    accent: "#ff927d",
};"##,
    ),
    (
        "compare",
        r#"export default {
    name: "Compare",
    inputs: { a: number(), b: input(number(), 0) }, outputs: { result: boolean() },
    execute: ({ a, b }) => ({ result: a > b }),
};"#,
    ),
    (
        "counter",
        r#"export default {
    name: "Counter",
    inputs: { trigger: boolean(), reset: input(optional(boolean()), false, "") }, outputs: { total: number() },
    execute: (given, last) => ({ total: given.reset ? 0 : (last.total ?? 0) + (given.trigger && last.trigger === false ? 1 : 0) }),
    display: ({ outputs }) => [ui.readout(outputs.total)],
};"#,
    ),
    (
        "delay",
        r#"export default {
    name: "Delay",
    inputs: { value: union(any(), array(any())), delay: input(number(), 0.1) }, outputs: () => ({ value: typeOf("value") }),
    execute({ value, delay }, { value: last = null, came, queue = [] }) {
        const comes = came === undefined || value !== came;
        if (!queue.length && !comes) return;
        const now = performance.now(), next = comes ? [...queue, { value, due: now + 1000 * delay }] : [...queue];
        while (next.length && next[0].due <= now) last = next.shift().value;
        return { value: last, came: value, queue: next };
    },
    display: () => [ui.number("delay", { min: 0 })],
};"#,
    ),
    (
        "equals",
        r#"export default {
    name: "Equals",
    inputs: { a: union(any(), array(any())), b: union(any(), array(any())) }, outputs: { result: boolean() },
    execute: ({ a, b }) => ({ result: a === b }),
};"#,
    ),
    (
        "hold",
        r#"export default {
    name: "Hold",
    inputs: { value: union(any(), array(any())), open: input(boolean(), false) }, outputs: () => ({ value: typeOf("value") }),
    execute: ({ open, value }, last) => ({ value: open ? value : last.value ?? null }),
    display: () => [ui.fixed(20, 20, gp.div().sizeFull().onPress(ui.flip("open")))],
};"#,
    ),
    (
        "image",
        r#"import { watchFile } from "@gemma/core/internal.ts";
export default {
    name: "Image", restart: ["file"],
    inputs: { file: input(address(".png"), "") }, outputs: { image: texture() },
    async execute({ file }) {
        if (!file) return null;
        const bytes = await Bun.file(watchFile(file)).bytes();
        return { image: createTexture({ width: 1, height: 1 }, bytes.slice(0, 4)) };
    },
    display: () => [ui.textLine("file", { press: ui.file("file", { filters: [["Pictures", ["png"]]] }) })],
};"#,
    ),
    (
        "list",
        r#"export default {
    name: "List",
    settings: { kind: setting(choice("List", "Vector"), "List") },
    inputs: ({ kind }) => ({ in: () => input(optional(kind === "Vector" ? number() : any()), null, "", { label: "Item" }) }),
    outputs({ kind }) {
        const { length } = Object.values(typeOf("in") ?? {}), types = Object.values(typeOf("in") ?? {}).filter(Boolean);
        return { value: kind === "Vector" ? vector(length) : array(types.length ? union(...types) : number(), length) };
    },
    execute: ({ in: wires }) => ({ value: Object.values(wires).map(item => item ?? null) }),
};"#,
    ),
    (
        "math",
        r#"export default {
    name: "Math",
    settings: { op: setting(choice("Add", "Subtract", "Multiply"), "Add") },
    inputs: { a: number(), b: input(number(), 0) }, outputs: { result: number() },
    execute: ({ a, b, op }) => ({ result: a === null || b === null ? null : { Add: a + b, Subtract: a - b, Multiply: a * b }[op] }),
};"#,
    ),
    (
        "mix",
        r#"export default {
    name: "Mix",
    settings: {
      weights: setting(any(), {}, "", { check(weights) { if (!Object.values(weights).every(n => n >= 0)) throw "Every weight is at least 0"; } }),
    },
    inputs: { color: () => input(optional(color()), null) },
    outputs: { mixed: color() },
    execute({ color, weights: known }) {
        const weights = Object.entries(color).map(([name, color]) => color ? known[name] ?? 1 : 0), total = weights.reduce((sum, n) => sum + n, 0);
        return total ? { mixed: [0, 1, 2].map(i => Object.values(color).reduce((sum, color, k) => sum + (color?.[i] ?? 0) * (weights[k] / total), 0)) } : null;
    },
    display({ ports, outputs }) {
        const color = instruments.colorHex(ports.color.length ? outputs.mixed : null);
        return [ui.fixed(20, 20, instruments.face(20, 20, ({ draw }) => color && draw.rect(0, 0, 20, 20, { fill: color })))];
    },
};"#,
    ),
    (
        "number",
        r#"export default {
    name: "Number",
    settings: { value: setting(number(), 0) }, outputs: { value: number() },
    execute: ({ value }) => ({ value }),
    display: () => [ui.ports(ui.number("value"), { output: "value" })],
};"#,
    ),
    (
        "repeat",
        r#"export default {
    name: "Repeat",
    inputs: { list: array(any()), count: input(number(), 2) },
    outputs({ count }) {
        const { items = number(), length } = typeOf("list") ?? {};
        return { repeated: array(items, length === undefined ? undefined : length * count) };
    },
    execute: ({ list, count }) => ({ repeated: list && list.flatMap(value => Array(count).fill(value)) }),
};"#,
    ),
    (
        "switch",
        r#"export default {
    name: "Switch",
    settings: { chosen: setting(any()) },
    inputs: {
      index: input(optional(union(boolean(), number())), null, ""),
      case: i => input(i < 2 ? union(any(), array(any())) : optional(union(any(), array(any()))), null, "", { label: String(i) }),
    },
    outputs() {
        const cases = Object.values(typeOf("case") ?? {}).filter(Boolean);
        return { selected: cases.length > 1 ? union(...cases) : cases[0] ?? literal(null) };
    },
    execute({ index, chosen, case: cases }) {
        const names = Object.keys(cases), name = typeOf("index") ? names[Number(index)] : names.includes(chosen) ? chosen : names.find(name => cases[name] != null);
        return name ? { selected: cases[name] } : null;
    },
};"#,
    ),
    (
        "text",
        r#"const names = text => [...new Set([...text.matchAll(/\{([^{}]+)\}/g)].map(found => found[1]))];
export default {
    name: "Text",
    settings: { text: setting(string(), "") },
    inputs: ({ text }) => Object.fromEntries(names(text).map(name => [name, input(optional(union(number(), string(), boolean())), null, "")])),
    outputs: { text: string() },
    execute: (given) => ({ text: given.text.replace(/\{([^{}]+)\}/g, (whole, name) => given[name] ?? whole) }),
    display: () => [ui.textLine("text")],
};"#,
    ),
    (
        "toggle",
        r#"export default {
    name: "Toggle",
    settings: { on: setting(boolean(), false) }, outputs: { on: boolean() },
    execute: ({ on }) => ({ on }),
    display: () => [ui.fixed(20, 20, gp.div().sizeFull().onPress(ui.flip("on")))],
};"#,
    ),
];

pub fn expect(kind: &str) {
    let shipped = gemma::Project::open(env!("CARGO_MANIFEST_DIR")).unwrap();
    let mut names = shipped.nodes.keys().map(|key| super::sources::split(key).1);
    assert!(
        !names.any(|name| name == kind) || NODES.iter().any(|(name, _)| *name == kind),
        "The editor tests have no {kind} node: write a small one in {}.",
        file!()
    );
}
