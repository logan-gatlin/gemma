pub const NODES: &[(&str, &str)] = &[
    (
        "alarm",
        r#"export default class {
    static meta = { name: "Alarm" };
    static test = 'fields duration:number start:boolean; in duration start; out ringing:boolean remaining:number';
    duration = 1;
    start = false;
    execute(given) { return given.map(({ duration, start }) => ({ ringing: start, remaining: duration })); }
}"#,
    ),
    (
        "button",
        r#"export default class {
    static meta = { name: "Button" };
    pressed = false;
    static test = 'fields pressed:boolean; in pressed; out pressed:boolean';
    execute(given) { return given.map(({ pressed }) => ({ pressed })); }
    display() { return gp.div().size(60).onDrag(({ held }) => ({ pressed: held })).ports({ output: "pressed" }); }
}"#,
    ),
    (
        "clock",
        r#"export default class {
    static meta = { name: "Clock" };
    static test = 'out elapsed:number';
    execute() { return [{ elapsed: performance.now() / 1000 }]; }
    display() { return gp.text(String(performance.now())); }
}"#,
    ),
    (
        "color",
        r##"export default class {
    static meta = { name: "Color", description: "A color that you pick", accent: "#ff927d" };
    hue = 30;
    saturation = 1;
    brightness = 1;
    static test = 'fields hue:number saturation:number brightness:number; in hue saturation brightness; out color:color';
    execute(given) {
        return given.map(({ hue, saturation, brightness }) => {
            if ([hue, saturation, brightness].includes(null)) return { color: null };
            const color = [5, 3, 1].map(n => {
                const k = (n + hue / 60) % 6;
                return brightness * (1 - saturation * Math.max(0, Math.min(k, 4 - k, 1)));
            });
            return { color: [...color, 1] };
        });
    }
    display() {
        const { outputs, index } = all(), color = outputs[index]?.color;
        const code = color ? gp.hex(color.slice(0, 3)).toUpperCase() : "";
        return gp.text(code).edit("hue", { text: code });
    }
}"##,
    ),
    (
        "compare",
        r#"export default class {
    static meta = { name: "Compare" };
    b = 0;
    static test = 'fields b:number; in a:number b; out result:boolean';
    execute(given) { return given.map(({ a, b }) => ({ result: a > b })); }
}"#,
    ),
    (
        "counter",
        r#"export default class {
    static meta = { name: "Counter" };
    reset = false;
    static test = 'fields reset:boolean; in trigger:boolean reset?; out total:number';
    counts = [];
    execute(given) {
        this.counts = given.map(({ trigger, reset }, i) => {
            const last = this.counts[i];
            const total = reset ? 0 : (last?.total ?? 0) + (trigger && last?.trigger === false ? 1 : 0);
            return { trigger, total };
        });
        return this.counts.map(({ total }) => ({ total }));
    }
    display() { return gp.text(this.counts[all().index]?.total ?? 0); }
}"#,
    ),
    (
        "delay",
        r#"export default class {
    static meta = { name: "Delay" };
    delay = 0.1;
    static test = 'fields delay:number; in value:T delay; out value:T';
    lines = [];
    execute(given) {
        this.lines.length = given.length;
        return given.map(({ value, delay }, i) => {
            const line = this.lines[i] ??= { queue: [], held: null };
            if (value !== line.came) {
                line.came = value;
                line.queue.push({ value, due: performance.now() + 1000 * delay });
            }
            while (line.queue.length && line.queue[0].due <= performance.now()) line.held = line.queue.shift().value;
            return { value: line.held };
        });
    }
}"#,
    ),
    (
        "equals",
        r#"export default class {
    static meta = { name: "Equals" };
    static test = 'in a:unknown b:unknown; out result:boolean';
    execute(given) { return given.map(({ a, b }) => ({ result: a === b })); }
}"#,
    ),
    (
        "hold",
        r#"export default class {
    static meta = { name: "Hold" };
    open = false;
    static test = 'fields open:boolean; in value:T open; out value:T';
    held = [];
    execute(given) {
        this.held = given.map(({ open, value }, i) => open ? value : this.held[i] ?? null);
        return this.held.map(value => ({ value }));
    }
    display({ open }) { return gp.div().size(20).onPress({ open: !open }); }
}"#,
    ),
    (
        "image",
        r#"import { watchFile } from "@gemma/core/internal.ts";
export default class {
    static meta = { name: "Image" };
    file = "";
    static test = 'fields file:address(.png); in file; out image:texture';
    async execute(given) {
        return Promise.all(given.map(async ({ file }) => {
            if (!file) return { image: null };
            signal();
            const bytes = await Bun.file(watchFile(file)).bytes();
            return { image: { width: 1, height: 1, data: bytes.slice(0, 4) } };
        }));
    }
}"#,
    ),
    (
        "list",
        r#"export default class {
    static meta = { name: "List" };
    static test = 'args kind:string; in in*?:T; out value:T[]';
    constructor(kind = "List") { this.kind = kind; }
    execute(given) { return given.map(({ in: value }) => ({ value })); }
}"#,
    ),
    (
        "math",
        r#"export default class {
    static meta = { name: "Math" };
    static test = 'args op:string; fields b:number; in a:number b; out result:number';
    constructor(op = "Add") { this.op = op; }
    b = 0;
    execute(given) {
        return given.map(({ a, b }) => ({
            result: a === null || b === null ? null : { Add: a + b, Subtract: a - b, Multiply: a * b }[this.op],
        }));
    }
}"#,
    ),
    (
        "mix",
        r#"import { rowKeys } from "@gemma/core/internal.ts";
export default class {
    static meta = { name: "Mix" };
    weights = {};
    static test = 'fields weights:unknown; in color*?:color weights; out mixed:color';
    execute(given) {
        return given.map(({ color, weights }) => {
            const colors = rowKeys("color").map((key, i) => [key, color[i]]).filter(([, value]) => value);
            const weight = name => weights?.[name] ?? 1;
            const total = colors.reduce((sum, [name]) => sum + weight(name), 0);
            return { mixed: total ? [0, 1, 2, 3].map(i =>
                colors.reduce((sum, [name, value]) => sum + value[i] * (weight(name) / total), 0)) : null };
        });
    }
    display() {
        const { outputs, index } = all(), mixed = outputs[index]?.mixed;
        return gp.canvas(({ draw }) => {
            if (mixed) draw.rect(0, 0, 20, 20, { fill: gp.hex(mixed) });
        }, { width: 20, height: 20 });
    }
}"#,
    ),
    (
        "number",
        r#"export default class {
    static meta = { name: "Number" };
    value = 0;
    static test = 'fields value:number; in value; out value:number';
    execute(given) { return given.map(({ value }) => ({ value })); }
}"#,
    ),
    (
        "repeat",
        r#"export default class {
    static meta = { name: "Repeat" };
    count = 2;
    static test = 'fields count:number; in list:T[] count; out repeated:T[]';
    execute(given) {
        return given.map(({ list, count }) => ({
            repeated: list === null ? null : list.flatMap(value => Array(count).fill(value)),
        }));
    }
}"#,
    ),
    (
        "switch",
        r#"import { rowKeys } from "@gemma/core/internal.ts";
export default class {
    static meta = { name: "Switch" };
    chosen = "";
    static test = 'fields chosen:string; in index?:boolean|number case*2:T chosen; out selected:T';
    execute(given) {
        return given.map(({ index, chosen, case: cases }) => {
            const keys = rowKeys("case");
            const picked = index == null ? keys.indexOf(chosen) : Number(index);
            return { selected: picked < 0 ? cases.find(item => item != null) ?? null : cases[picked] ?? null };
        });
    }
}"#,
    ),
    (
        "text",
        r#"import { internal, rowKeys } from "@gemma/core/internal.ts";
export default class {
    static meta = { name: "Text" };
    static test = 'args text:string; in parts*?:number|string|boolean; out text:string';
    static [internal] = {
        rows({ text }) {
            const names = new Set([...text.matchAll(/\{([^{}]+)\}/g)].map(found => found[1]));
            return { parts: [...names].map(key => ({ key })) };
        },
    };
    constructor(text = "") { this.text = text; }
    execute(given) {
        const names = rowKeys("parts");
        return given.map(({ parts }) => ({ text: this.text.replace(/\{([^{}]+)\}/g, (whole, key) => parts[names.indexOf(key)] ?? whole) }));
    }
}"#,
    ),
    (
        "toggle",
        r#"export default class {
    static meta = { name: "Toggle" };
    on = false;
    static test = 'fields on:boolean; in on; out on:boolean';
    execute(given) { return given.map(({ on }) => ({ on })); }
    display({ on }) { return gp.div().size(20).onPress({ on: !on }); }
}"#,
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
