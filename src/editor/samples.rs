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
    execute: ({ inputs: { a, b } }) => ({ result: a > b }),
};"#,
    ),
    (
        "counter",
        r#"export default {
    name: "Counter", remembers: true,
    inputs: { trigger: boolean(), reset: input(boolean(), false, "", { role: "optional" }) }, outputs: { total: number() },
    execute: ({ inputs: { reset }, previous, rises }) => ({ total: reset ? 0 : (previous?.outputs.total ?? 0) + (rises("trigger") ? 1 : 0) }),
    display: ({ outputs }) => [ui.readout(outputs.total)],
};"#,
    ),
    (
        "delay",
        r#"export default {
    name: "Delay", remembers: true, everyTick: true,
    inputs: { value: any(), delay: input(number(), 0.1) }, outputs: ({ shapes }) => ({ value: shapes.value }),
    execute({ inputs: { value, delay }, previous, changed, tick, ticksFor, saveState, rest }) {
        const queue = [...previous?.state ?? []];
        let result = previous?.outputs.value ?? null;
        if (!previous || changed("value")) queue.push({ value, due: tick + ticksFor(delay) });
        while (queue[0]?.due <= tick) result = queue.shift().value;
        saveState(queue);
        if (!queue.length) rest();
        return { value: result };
    },
    display: () => [ui.number("delay", { min: 0 })],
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
    name: "Hold", remembers: true,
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
    outputs({ shapes, names, connected, config }) {
        const count = shapes.in.length, wired = shapes.in.filter((_, i) => connected.includes(names.in[i]));
        return { value: config.kind === "Vector" ? vector(count) : array(wired.length ? union(...wired) : number(), count) };
    },
    execute: ({ inputs }) => ({ value: withGaps(inputs.in) }),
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
    config: { weights: {} }, validate: { weights(weights) { if (!Object.values(weights).every(n => n >= 0)) throw "Every weight is at least 0"; } },
    inputs: { color: variadic(color()) },
    outputs: ({ shapes }) => shapes.color.length ? { mixed: color(3) } : {},
    execute({ inputs, names, config }) {
        const weights = names.color.map((name, i) => inputs.color[i] ? config.weights[name] ?? 1 : 0), total = weights.reduce((sum, n) => sum + n, 0);
        return total ? { mixed: [0, 1, 2].map(i => inputs.color.reduce((sum, color, k) => sum + (color?.[i] ?? 0) * (weights[k] / total), 0)) } : null;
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
    config: { value: 0 }, outputs: { value: number() },
    execute: ({ config: { value } }) => ({ value }),
    display: () => [ui.ports(ui.number("value"), { output: "value" })],
};"#,
    ),
    (
        "repeat",
        r#"export default {
    name: "Repeat",
    inputs: { list: array(any()), count: input(number(), 2) },
    outputs: ({ shapes, connected, config }) => ({ repeated: connected.includes("list") ? mapLength(shapes.list, n => n * config.count) : array(number()) }),
    execute: ({ inputs: { list, count } }) => ({ repeated: list && list.flatMap(value => Array(count).fill(value)) }),
};"#,
    ),
    (
        "switch",
        r#"export default {
    name: "Switch",
    config: { index: null },
    inputs: { index: input(union(boolean(), number()), null, "", { role: "override" }), case: variadic(any(), null, "", { min: 2 }) },
    labels: { inputs: { case: i => String(i) } },
    outputs({ shapes, names, connected }) {
        const cases = shapes.case.filter((_, i) => connected.includes(names.case[i]));
        return { selected: cases.length > 1 ? union(...cases) : cases[0] ?? literal(null) };
    },
    execute({ config, inputs, names: { case: names }, connected, forward }) {
        const name = connected.includes("index") ? names[Number(inputs.index)] : names.includes(config.index) ? config.index : names.find((_, i) => inputs.case[i] !== null);
        return name ? { selected: forward(name) } : null;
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
        r#"const names = text => [...new Set([...text.matchAll(/\{([^{}]+)\}/g)].map(found => found[1]))];
export default {
    name: "Text",
    config: { text: "" },
    inputs: ({ config }) => Object.fromEntries(names(config.text).map(name => [name, input(union(number(), string(), boolean()), null, "", { role: "optional" })])),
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
