pub const NODES: &[(&str, &str)] = &[
    (
        "alarm",
        r#"export default {
    name: "Alarm",
    inputs: { duration: input(number(), 1), start: input(boolean(), false) },
    outputs: { ringing: boolean(), remaining: number() },
    execute: ({ inputs: { duration, start } }) => ({ ringing: start, remaining: duration }),
};"#,
    ),
    (
        "button",
        r#"export default {
    name: "Button",
    config: { pressed: false }, outputs: { pressed: boolean() },
    execute: ({ config: { pressed } }) => ({ pressed }),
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
    config: { alpha: false },
    inputs: { hue: input(number(), 30), saturation: input(number(), 1), brightness: input(number(), 1) },
    outputs: ({ config }) => ({ color: color(config.alpha ? 4 : 3) }),
    execute({ config: { alpha }, inputs: { hue, saturation, brightness } }) {
        if ([hue, saturation, brightness].includes(null)) return null;
        const color = [5, 3, 1].map(n => {
            const k = (n + hue / 60) % 6;
            return brightness * (1 - saturation * Math.max(0, Math.min(k, 4 - k, 1)));
        });
        return { color: alpha ? [...color, 1] : color };
    },
    display({ output }) {
        const code = instruments.colorHex(output("color"))?.toUpperCase() ?? "";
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
    execute: ({ inputs: { a, b } }) => ({ result: a > b }),
};"#,
    ),
    (
        "counter",
        r#"import { role } from "@gemma/core";
export default {
    name: "Counter", stateful: true,
    inputs: { signal: boolean(), reset: role("optional", input(boolean(), false)) }, outputs: { total: number() },
    execute: ({ inputs: { reset }, previous, rises }) => ({ total: reset ? 0 : (previous?.outputs.total ?? 0) + (rises("signal") ? 1 : 0) }),
    display: ({ output }) => [ui.readout(output("total"))],
};"#,
    ),
    (
        "delay",
        r#"export default {
    name: "Delay", delay: "delay",
    inputs: { value: any(), delay: input(number(), 0.1) }, outputs: ({ shapes }) => ({ value: shapes.value }),
    execute: ({ forward }) => forward("value"),
    display: context => [ui.field(gp.text(JSON.stringify(context.delayCycle(1)))), ui.number("delay", { min: 0 })],
};"#,
    ),
    (
        "equals",
        r#"export default {
    name: "Equals",
    inputs: { a: any(), b: any() }, outputs: { result: boolean() },
    execute: ({ inputs: { a, b } }) => ({ result: a === b }),
};"#,
    ),
    (
        "hold",
        r#"export default {
    name: "Hold", stateful: true,
    inputs: { value: any(), open: input(boolean(), false) }, outputs: ({ shapes }) => ({ value: shapes.value }),
    execute: ({ inputs, previous }) => ({ value: inputs.open ? inputs.value : previous?.outputs.value ?? null }),
    display: () => [ui.fixed(20, 20, gp.div().sizeFull().onPress(ui.flip("open")))],
};"#,
    ),
    (
        "image",
        r#"export default {
    name: "Image", restart: ["file"],
    inputs: { file: input(string(), "") }, outputs: { image: texture() },
    async execute({ inputs: { file }, watchFile }) {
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
    config: { kind: "List" }, validate: { kind: choice("List", "Vector") },
    inputs: ({ config }) => ({ in: variadic(config.kind === "Vector" ? number() : any()) }),
    labels: ({ config }) => ({ inputs: { in: "Item" }, outputs: { value: config.kind } }),
    outputs({ shapes, connected, config }) {
        const count = Object.keys(shapes).length, wired = connected.map(key => shapes[key]);
        return { value: config.kind === "Vector" ? vector(count) : array(wired.length ? union(...wired) : number(), count) };
    },
    execute: ({ inputs }) => ({ value: withGaps(Object.values(inputs)) }),
};"#,
    ),
    (
        "math",
        r#"export default {
    name: "Math",
    inputs: { a: number(), b: input(number(), 0) }, outputs: { result: number() },
    config: { op: "Add" }, validate: { op: choice("Add", "Subtract", "Multiply") },
    execute: ({ inputs: { a, b }, config: { op } }) => ({ result: a === null || b === null ? null : { Add: a + b, Subtract: a - b, Multiply: a * b }[op] }),
};"#,
    ),
    (
        "mix",
        r#"export default {
    name: "Mix",
    config: { weights: {} }, validate: { weights: weights => Object.values(weights).every(n => n >= 0) },
    inputs: { color: variadic(color()) },
    outputs: ({ shapes }) => Object.keys(shapes).length ? { mixed: color(3) } : {},
    labels: { inputs: { color: "Color" } },
    execute({ inputs, config }) {
        const colors = Object.entries(inputs).filter(([, color]) => color);
        const weights = colors.map(([name]) => config.weights[name] ?? 1), total = weights.reduce((sum, n) => sum + n, 0);
        return colors.length ? { mixed: [0, 1, 2].map(i => colors.reduce((sum, [, color], k) => sum + color[i] * (weights[k] / total), 0)) } : null;
    },
    display({ ports, output }) {
        const color = instruments.colorHex("color0" in ports ? output("mixed") : null);
        return [ui.fixed(20, 20, instruments.face(20, 20, ({ draw }) => color && draw.rect(0, 0, 20, 20, { fill: color })))];
    },
};"#,
    ),
    (
        "number",
        r#"export default {
    name: "Number",
    config: { value: 0 }, outputs: { value: number() },
    execute: ({ config: { value } }) => ({ value }),
    display: () => [ui.ports(ui.number("value"), { output: "value" })],
};"#,
    ),
    (
        "repeat",
        r#"export default {
    name: "Repeat",
    inputs: { list: array(any()), copies: input(number(), 2) },
    outputs: ({ shapes, connected, config }) => ({ repeated: connected.includes("list") ? mapLength(shapes.list, n => n * config.copies) : array(number()) }),
    execute: ({ inputs: { list, copies } }) => ({ repeated: list && list.flatMap(value => Array(copies).fill(value)) }),
};"#,
    ),
    (
        "switch",
        r#"import { role } from "@gemma/core";
export default {
    name: "Switch",
    config: { index: null, choices: [null, null] },
    validate: {
        index: value => value === null || (typeof value === "string" && /^case(0|[1-9][0-9]*)$/.test(value)),
        choices: values => Array.isArray(values) && values.length >= 2 && values.every(value => value === null),
    },
    inputs: { index: role("override", union(boolean(), number())), case: variadic(any(), { items: "choices", min: 2 }) },
    labels: { inputs: { case: i => String(i) } },
    outputs({ shapes, connected }) {
        const cases = Object.keys(shapes).filter(key => key !== "index" && connected.includes(key)).map(key => shapes[key]);
        return { selected: cases.length > 1 ? union(...cases) : cases[0] ?? literal(null) };
    },
    execute({ config, inputs, connected, forward }) {
        const names = Object.keys(inputs).filter(key => key !== "index");
        const name = connected.includes("index") ? names[Number(inputs.index)] : names.includes(config.index) ? config.index : names.find(key => inputs[key] !== null);
        return name ? forward(name, "selected") : null;
    },
};"#,
    ),
    (
        "table",
        r#"export default {
    name: "Table",
    config: { table: { names: ["Name", "Value"], rows: [] }, top: 0 }, view: ["top"], outputs: { data: any() },
    execute: ({ config: { table } }) => ({ data: table.rows }),
};"#,
    ),
    (
        "text",
        r#"import { role } from "@gemma/core";
const names = text => [...new Set([...text.matchAll(/\{([^{}]+)\}/g)].map(found => found[1]))];
export default {
    name: "Text",
    config: { text: "" },
    inputs: ({ config }) => Object.fromEntries(names(config.text).map(name => [name, role("optional", union(number(), string(), boolean()))])),
    labels: ({ config }) => ({ inputs: Object.fromEntries(names(config.text).map(name => [name, name])) }),
    outputs: { text: string() },
    execute: ({ config, inputs }) => ({ text: config.text.replace(/\{([^{}]+)\}/g, (whole, name) => inputs[name] ?? whole) }),
    display: () => [ui.textLine("text")],
};"#,
    ),
    (
        "toggle",
        r#"export default {
    name: "Toggle",
    config: { on: false }, outputs: { on: boolean() },
    execute: ({ config: { on } }) => ({ on }),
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
