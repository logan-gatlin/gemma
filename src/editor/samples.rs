pub const NODES: &[(&str, &str)] = &[
    (
        "alarm",
        r#"export default class {
    static meta = { name: "Alarm" };
    static test = 'fields duration:number start:boolean; in duration start; out ringing:boolean remaining:number';
    duration = 1;
    start = false;
    execute({ duration, start }) { return { ringing: start, remaining: duration }; }
}"#,
    ),
    (
        "button",
        r#"export default class {
    static meta = { name: "Button" };
    pressed = false;
    static test = 'fields pressed:boolean; in pressed; out pressed:boolean';
    execute({ pressed }) { return { pressed }; }
    display() { return gp.div().size(60).onDrag(({ held }) => ({ pressed: held })).ports({ output: "pressed" }); }
}"#,
    ),
    (
        "clock",
        r#"export default class {
    static meta = { name: "Clock" };
    static test = 'out elapsed:number';
    execute() { return { elapsed: performance.now() / 1000 }; }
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
    execute({ hue, saturation, brightness }) {
            const color = [5, 3, 1].map(n => {
                const k = (n + hue / 60) % 6;
                return brightness * (1 - saturation * Math.max(0, Math.min(k, 4 - k, 1)));
            });
            return { color: [...color, 1] };
    }
    display(_, result) {
        const color = result?.color;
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
    execute({ a, b }) { return { result: a > b }; }
}"#,
    ),
    (
        "counter",
        r#"export default class {
    static meta = { name: "Counter" };
    reset = false;
    static test = 'fields reset:boolean; in trigger:boolean reset?; out total:number';
    total = 0;
    execute({ trigger, reset }) {
        if (reset) this.total = 0;
        else if (trigger && this.trigger === false) this.total++;
        this.trigger = trigger;
        return { total: this.total };
    }
    display() { return gp.text(this.total); }
}"#,
    ),
    (
        "delay",
        r#"export default class {
    static meta = { name: "Delay" };
    delay = 0.1;
    static test = 'fields delay:number; in value:T delay; out value:T';
    queue = [];
    execute({ value, delay }) {
        if (value !== this.came) {
            this.came = value;
            this.queue.push({ value, due: performance.now() + 1000 * delay });
        }
        while (this.queue.length && this.queue[0].due <= performance.now()) this.held = this.queue.shift().value;
        return { value: this.held };
    }
}"#,
    ),
    (
        "equals",
        r#"export default class {
    static meta = { name: "Equals" };
    static test = 'in a:unknown b:unknown; out result:boolean';
    execute({ a, b }) { return { result: a === b }; }
}"#,
    ),
    (
        "hold",
        r#"export default class {
    static meta = { name: "Hold" };
    open = false;
    static test = 'fields open:boolean; in value:T open; out value:T';
    execute({ open, value }) {
        if (open) this.held = value;
        return { value: this.held };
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
    async execute({ file }) {
        if (!file) return;
            signal();
            const bytes = await Bun.file(watchFile(file)).bytes();
            return { image: { width: 1, height: 1, data: bytes.slice(0, 4) } };
    }
}"#,
    ),
    (
        "list",
        r#"export default class {
    static meta = { name: "List" };
    static test = 'args kind:string; in in*?:T; out value:T[]';
    constructor(kind = "List") { this.kind = kind; }
    execute({ in: value }) { return { value }; }
}"#,
    ),
    (
        "math",
        r#"export default class {
    static meta = { name: "Math" };
    static test = 'args op:string; fields b:number; in a:number b; out result:number';
    constructor(op = "Add") { this.op = op; }
    b = 0;
    execute({ a, b }) {
        return {
            result: { Add: a + b, Subtract: a - b, Multiply: a * b }[this.op],
        };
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
    execute({ color, weights }) {
        const colors = rowKeys("color").map((key, i) => [key, color[i]]).filter(([, value]) => value);
            const weight = name => weights?.[name] ?? 1;
            const total = colors.reduce((sum, [name]) => sum + weight(name), 0);
            return { mixed: total ? [0, 1, 2, 3].map(i =>
                colors.reduce((sum, [name, value]) => sum + value[i] * (weight(name) / total), 0)) : undefined };
    }
    display(_, result) {
        const mixed = result?.mixed;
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
    execute({ value }) { return { value }; }
}"#,
    ),
    (
        "repeat",
        r#"export default class {
    static meta = { name: "Repeat" };
    count = 2;
    static test = 'fields count:number; in item:T count; out repeated:T[]';
    execute({ item, count }) { return { repeated: Array(count).fill(item) }; }
}"#,
    ),
    (
        "switch",
        r#"import { rowKeys } from "@gemma/core/internal.ts";
export default class {
    static meta = { name: "Switch" };
    chosen = "";
    static test = 'fields chosen:string; in index?:boolean|number case*2?:T chosen; out selected:T';
    execute({ index, chosen, case: cases }) {
        const keys = rowKeys("case");
            const picked = index == null ? keys.indexOf(chosen) : Number(index);
            return { selected: picked < 0 ? cases.find(item => item != null) : cases[picked] };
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
    execute({ parts }) {
        const names = rowKeys("parts");
        return { text: this.text.replace(/\{([^{}]+)\}/g, (whole, key) => parts[names.indexOf(key)] ?? whole) };
    }
}"#,
    ),
    (
        "toggle",
        r#"export default class {
    static meta = { name: "Toggle" };
    on = false;
    static test = 'fields on:boolean; in on; out on:boolean';
    execute({ on }) { return { on }; }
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
