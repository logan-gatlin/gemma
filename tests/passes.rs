use crate::common::graph;
use crate::fixture::Fixture;
use crate::{
    common::{graphics, library_node, needs_graphics, node_path},
    patience::until,
};
use gemma::{Engine, LiveGraph, MediaBuffer, Presenter};
use gemma_shared::system::{read_at, write_at};
use serde_json::{Value, json};
use std::{
    fs::{File, write},
    path::Path,
    task::Poll,
    time::Duration,
};

const FLAT: &str = "
    import { pass } from 'ROOT/libraries/graphics/index.ts';
    export default class {
        color = [0, 0, 0, 1];
        size = [4, 2];
        static test = 'fields color:unknown size:number[]; in color size; out image:texture';
        execute(rows) { return rows.map(given => given.color === null ? { image: null } : pass(`input color: vec4f;\nfn draw(at: vec2f) -> vec4f { return color; }`, given)); }
    };";
const SUM: &str = "
    import { pass } from 'ROOT/libraries/graphics/index.ts';
    export default class {
        static test = 'in a:texture b:texture; out image:texture';
        execute(rows) { return rows.map(given => pass(`input a: texture;
            input b: texture;
            fn draw(at: vec2f) -> vec4f { return textureLoad(a, vec2i(at), 0) + textureLoad(b, vec2i(at), 0); }`, given)); }
    };";
const SCALE: &str = "
    import { pass } from 'ROOT/libraries/graphics/index.ts';
    export default class {
        factor = 1;
        static test = 'fields factor:number; in factor image:texture; out image:texture';
        execute(rows) { return rows.map(given => pass(`input image: texture;
            input factor: f32;
            fn draw(at: vec2f) -> vec4f { return vec4f(look(image, at).rgb * factor, look(image, at).a); }`, { ...given, ...given })); }
    };";
const KINDS: &str = "
    import { pass } from 'ROOT/libraries/graphics/index.ts';
    const code = `input white: texture;
        input none: texture;
        input factor: f32;
        input turns: i32;
        input on: bool;
        input way: vec2f;
        input ink: color;
        input row: array<f32>;
        input spots: array<vec3f>;
        input empty: array<vec2f>;
        input held: f32, 1 to 3;
        input drift: vec2f, 2 to 3;
        input free: gray = 1;
        input shut: gray = 1;
        input pair: map;
        input gaps: array<vec2f>;
        input extraA: array<f32>;
        input extraB: array<f32>;
        input extraC: array<f32>;
        input extraD: array<f32>;
        output passed: texture;
        fn isGap(n: f32) -> bool { return (bitcast<u32>(n) & 0x7fffffffu) > 0x7f800000u; }
        fn draw(at: vec2f) -> vec4f {
            let seen = array(factor, f32(turns % 2), select(0.0, 1.0, on), way.y, ink.g, row[rowCount - 1], spots[1].z, f32(emptyCount), look(none, at).a, look(white, at).a,
                held, drift.x, drift.y, look(free, at).r, look(shut, at).r, look(pair, at).g, f32(gapsCount), f32(isGap(gaps[0].y)), gaps[1].y, extraA[0] + extraB[0] + extraC[0] + extraD[0]);
            passed = vec4f(0.5, 0, 0, 1);
            return vec4f(seen[i32(at.x)], 0, 0, 1);
        }`;
    export default class {
        static test = 'out seen:number[] faults:string[]';
        execute() {
            const white = { width: 20, height: 1, data: new Uint8Array(80).fill(255) }, read = image => [...image.data].filter((_, i) => i % 4 === 0);
            const pair = { width: 1, height: 1, data: new Float32Array([3, 4]) };
            const given = {
                factor: 3, turns: 16777217.8, on: true, way: [4, 5], ink: [1, 1, 1, 0.5], row: Float32Array.of(9, 8, 7), spots: [[1, 2, 3], [4, 5, 6]], empty: [], none: undefined, white,
                held: 9, drift: [0, 9], free: undefined, shut: null, pair, gaps: [null, [7, 8]], extraA: [2], extraB: [3], extraC: [4], extraD: [5],
            };
            const { image, passed } = pass(code, given), seen = [...read(image), read(passed)[0]];
            const faults = [
                { factor: undefined }, { turns: 3e9 }, { way: [1, 2, 3] }, { spots: 1 }, { spots: [[1, 2, 3], [1, 2]] }, { white: 1 }, { size: 8 }, { on: null }, { row: null },
            ].map(odd => {
                try { return String(pass(code, { ...given, ...odd })); } catch ({ message }) { return message; }
            });
            return [{ seen, faults }];
        }
    };";
const GRAY: &str = "
    export default class {
        format = 'r8';
        level = 0;
        static test = 'fields format:string level:number; in format level; out image:texture';
        execute(rows) { return rows.map(({ format, level }) => ({
            image: { width: 4, height: 2, data: format === 'rgba16f' ? new Float16Array(32).fill(level) : format === 'r32f' ? new Float32Array(8).fill(level) : new Uint8Array(8).fill(level) },
        })); }
    };";
const LEVELS: &str = "export default class {
    static test = 'out image:texture';
    execute() { return [{ image: { width: 256, height: 1, data: Uint8Array.from({ length: 1024 }, (_, i) => i % 4 < 3 ? i >> 2 : 255) } }]; }
};";
const ANSWERS: &str = "export default class {
    static test = 'out text:string';
    execute() {
        const { card } = globalThis[Symbol.for('gemma.media')];
        const note = new Uint8Array(new SharedArrayBuffer(16));
        new TextEncoder().encodeInto('torn', note);
        const told = [1, -4, -1, -3, 0].map(status => {
            const cells = new Int32Array(new SharedArrayBuffer(16));
            cells[0] = status;
            try { return card.answer({ cells, note }); } catch ({ message, passing }) { return passing ?? message; }
        });
        return [{ text: told.join() }];
    }
};";
const TRAIL: &str = "
    import { pass } from 'ROOT/libraries/graphics/index.ts';
    import { budget } from 'ROOT/libraries/graphics/pass.ts';
    budget.card = 16 * 1024 * 1024;
    export default class {
        static test = 'out image:texture taken:number';
        image = null;
        taken = 0;
        execute() { performance.now();
            const { image } = pass(`input image: texture;
                fn draw(at: vec2f) -> vec4f { return textureLoad(image, vec2i(at), 0) + vec4f(1.0 / 255.0, 0.0, 0.0, 1.0); }`,
                { size: [256, 256], image: this.image });
            this.image = image;
            this.taken = Math.max(budget.taken, this.taken);
            return [{ image, taken: this.taken }];
        }
    };";
const STAGE: &str = "
    import { fromRecord } from 'ROOT/libraries/graphics/pass.ts';
    import { transforms } from '@gemma/core';
    import { mesh, vector } from '@gemma/core/internal.ts';
    import { cameras, objects } from '@gemma/scene';
    const camera = cameras.from({ position: [0, 0, 5], target: [0, 0, 0], frame: [8, 1], clip: [1, 9], lens: 'Orthographic', height: 1 });
    let geometry;
    const map = data => ({ width: 8, height: 1, data: Float32Array.from(data) });
    export default class {
        static test = 'out scene:@scene/render.scene';
        execute() {
            const tick = Math.round(performance.now() / 1000 / delta());
            geometry ??= fromRecord(mesh({ position: vector(3), normal: vector(3) }), { position: Array(9).fill(0), normal: Array(9).fill(0) });
            const thing = x => ({ geometry, placement: transforms.from({ position: [x, 0, 0] }) });
            return [{ scene: { camera, objects: [thing(tick), thing(0)],
                depthMap: map([5, 5, 5, 5, 5, 5, 5, 4 + tick % 2]), objectMap: map([1, 1, 1, 0, 2, 2, 2, 2]) } }];
        }
    };";
const CROWD: &str = "
    import { fromRecord } from 'ROOT/libraries/graphics/pass.ts';
    import { mesh, vector } from '@gemma/core/internal.ts';
    import { copied } from 'ROOT/libraries/scene/copies.ts';
    import { cameras, objects } from '@gemma/scene';
    const camera = cameras.from({ position: [0, 0, 5], target: [0, 0, 0], frame: [8, 1], clip: [1, 9], lens: 'Orthographic', height: 1 });
    const map = data => ({ width: 8, height: 1, data: Float32Array.from(data) });
    let square;
    export default class {
        static test = 'out scene:@scene/render.scene';
        execute() {
            square ??= fromRecord(mesh({ position: vector(3), normal: vector(3) }), { position: [-1, -1, 0, 1, -1, 0, 1, 1, 0, -1, -1, 0, 1, 1, 0, -1, 1, 0].map(n => n / 2), normal: Array(18).fill(1) });
            const [id, across, seen] = Math.round(performance.now() / 1000 / delta()) % 2 ? [[7, 8], [-2.5, 1.5], [0, 1, 0, 0, 0, 1, 0, 0]] : [[8, 9], [0.5, 3.5], [0, 0, 0, 0, 1, 0, 0, 1]];
            const places = across.map((x, i) => ({ position: [x, 0, 0], id: id[i] }));
            return [{ scene: { camera, objects: [objects.from({ geometry: copied(square, places, 'Origin').copies })], depthMap: map(seen.map(n => n ? 5 : 9)), objectMap: map(seen) } }];
        }
    };";
const VIEW: &str = "
    import { pass } from 'ROOT/libraries/graphics/index.ts';
    const swapped = image => pass(`input image: texture;\nfn draw(at: vec2f) -> vec4f { return textureLoad(image, vec2i(at), 0).bgra; }`, { image }).image;
    const text = image => image ? glance(image)?.data.slice(0, 4).join() : 'nothing';
    export default class {
        swaps = false;
        static test = 'fields swaps:boolean; in swaps image:texture; out image:texture';
        execute(rows) { return rows.map(({ image, swaps }) => ({ image: image && swaps ? swapped(image) : image })); }
        display({image}) { const outputs = all().outputs[0] ?? {}; return gp.text('in ' + text(image)).child(gp.text('out ' + text(outputs.image))); }
    };";
const NARROW: &str = "
    import { readFileSync } from 'node:fs';
    import { createRequire } from 'node:module';
    const { GPUDevice: { prototype: device }, GPUTexture: { prototype: texture } } = createRequire('ROOT/libraries/graphics/')('webgpu').globals;
    const { createTexture, popErrorScope } = device, { destroy } = texture, large = new Set();
    let refused = false;
    process.getBuiltinModule = () => null;
    device.createTexture = function (shape) {
        const wide = shape.size[0] === 1024;
        refused = wide && large.size >= Number(readFileSync('DIR/places', 'utf8'));
        const made = createTexture.call(this, refused ? { ...shape, size: [1, 1] } : shape);
        if (wide && !refused) large.add(made);
        return made;
    };
    device.popErrorScope = async function () {
        const found = refused ? { message: 'no place' } : null;
        refused = false;
        return await popErrorScope.call(this) ?? found;
    };
    texture.destroy = function () { large.delete(this); destroy.call(this); };";
const DOOR: &str = "
    const name = Symbol.for('gemma.connect'), connect = globalThis[name];
    globalThis[name] = url => connect(String(url).endsWith('/pass-worker.ts') ? new URL('./worker.js', import.meta.url) : url);";
const PHOTO: &str = "export default class {
    static test = 'out image:texture';
    execute() { return [{ image: { width: 1024, height: 1024, data: Uint8Array.from({ length: 4 << 20 }, (_, i) => i % 4 % 3 ? 0 : 255) } }]; }
};";
const TURNS: &str = "
    import 'DIR/door.js';
    import { pass } from 'ROOT/libraries/graphics/index.ts';
    import { budget } from 'ROOT/libraries/graphics/pass.ts';
    budget.card = 40 * 1024 * 1024;
    const code = `input image: texture;\nfn draw(at: vec2f) -> vec4f { return textureLoad(image, vec2i(at), 0).brga; }`;
    export default class {
        times = 1;
        static test = 'fields times:number; in times image:texture; out image:texture';
        execute(rows) { return rows.map(given => ({ image: given.image && Array(given.times).fill().reduce(image => pass(code, { image }).image, given.image) })); }
        display() { const { image } = all().outputs[0] ?? {}; try { return gp.text(image && glance(image)?.data.slice(0, 4).join() || 'nothing'); } catch (error) { return gp.text(error.message); } }
    };";
const AGAIN: &str = "
    import 'DIR/door.js';
    import { writeFileSync } from 'node:fs';
    import { pass } from 'ROOT/libraries/graphics/index.ts';
    import { pictureOf } from 'ROOT/libraries/graphics/pass.ts';
    export default class {
        static test = 'out text:string';
        execute() {
            const photo = { width: 1024, height: 1024, data: new Uint8Array(4 << 20).fill(255) }, told = [];
            for (const places of [1, 9]) {
                const { image } = pass(`input photo: texture;\ninput places: f32;\nfn draw(at: vec2f) -> vec4f { return textureLoad(photo, vec2i(at), 0) + places * 0.0; }`, { size: [8, 8], photo, places });
                const ticket = pictureOf(image).glance(8, 8, true);
                writeFileSync('DIR/places', String(places));
                try { told.push(ticket.take(true).data[0]); } catch ({ passing }) { told.push(passing); }
            }
            return [{ text: told.join() }];
        }
    };";
const READER: &str = "export default class {
    static test = 'in image:texture; out text:string';
    async execute([{ image }]) { return [{ text: glance(image).data.slice(0, 4).join() }]; }
};";
const SWELL: &str = "
    import { mesh, points, vector } from '@gemma/core/internal.ts';
    import { columnOf } from 'ROOT/libraries/graphics/internal.ts';
    import { computeColumns, fromRecord } from 'ROOT/libraries/graphics/pass.ts';
    const code = `@group(0) @binding(1) var<storage, read> old: array<f32>;
        @group(0) @binding(2) var<storage, read_write> grown: array<f32>;
        @compute @workgroup_size(9) fn main(@builtin(global_invocation_id) id: vec3u) { grown[id.x] = old[id.x] + 1; }`;
    export default class {
        static test = 'out mesh:mesh(position:vector3) dots:points(position:vector3)';
        execute() {
            performance.now();
            const swollen = last => computeColumns({
                code, groups: 1, tables: [last ? columnOf(last, 'position') : new Float32Array(9)], columns: { position: 9 },
            });
            this.mesh = fromRecord(mesh({ position: vector(3) }), swollen(this.mesh));
            this.dots = fromRecord(points({ position: vector(3) }), { length: 3, ...swollen(this.dots) });
            return [{ mesh: this.mesh, dots: this.dots }];
        }
    };";
const POINTS: &str = "export default class {
    static test = 'in mesh:mesh(position:vector3) dots:points(position:vector3); out text:string';
    async execute([{ mesh, dots }]) { return [{ text: [...mesh.position, ...dots.position.slice(6)].join() }]; }
};";
const TORN: &str = "
    import { pass } from 'ROOT/libraries/graphics/index.ts';
    export default class {
        static test = 'out image:texture';
        execute() { return [pass('fn draw(at: vec2f) -> vec4f { return torn; }', { size: [4, 2] })]; }
    };";
const EMPTY: &str = "export default class { static test = 'out image:texture'; execute() { return [{ image: null }]; } };";

const LINE: &str = "
    import { texture } from '@gemma/core/internal.ts';
    import { fromRecord } from 'ROOT/libraries/graphics/pass.ts';
    import { blur } from 'BLUR';
    export default class {
        static test = 'out radii:number[]';
        execute() {
            const width = 601, height = 32, middle = 300;
            const line = fromRecord(texture(), { width, height, data: Uint8Array.from({ length: 4 * width * height }, (_, i) => (i >> 2) % width === middle ? 255 : 0) });
            const radii = [2, 6, 40, 130].map(radius => {
                const soft = blur(line, [radius, radius]).data;
                let sum = 0, spread = 0;
                for (let x = 0; x < width; x++) {
                    sum += soft[4 * x + 3];
                    spread += soft[4 * x + 3] * (x - middle) ** 2;
                }
                return 2 * Math.sqrt(spread / sum);
            });
            return [{ radii }];
        }
    };";

const BLURS: &str = "
    import { texture } from '@gemma/core/internal.ts';
    import { fromRecord, pixelsAs } from 'ROOT/libraries/graphics/pass.ts';
    import { lens } from 'ROOT/libraries/graphics/lens.ts';
    import { smearer } from 'ROOT/libraries/graphics/smear.ts';
    import { stream } from 'ROOT/libraries/graphics/stream.ts';
    import { surface } from 'ROOT/libraries/graphics/surface.ts';
    const width = 160, height = 100, flat = texel => fromRecord(texture(), { width, height, data: Uint8Array.from({ length: 4 * width * height }, (_, i) => texel(i >> 2)) });
    const white = flat(() => 255), glass = flat(() => 128), spot = flat(i => Math.hypot(i % width - 79.5, (i / width | 0) - 49.5) < 6 ? 255 : 0);
    const motion = fromRecord(texture(), { width, height, data: Float32Array.from({ length: 2 * width * height }, (_, i) => i % 2 ? 0 : 60) });
    const line = smearer('fn moved(at: vec2f, t: f32) -> vec2f { return at + vec2f(60.0 * t, 0); }');
    const shape = { blades: 0, rotation: 0, highlights: 4 };
    const kinds = {
        lens: image => lens(image, 30, shape), mapped: image => lens(image, 30, { ...shape, map: white }),
        line: image => line(image, 60, {}), stream: image => stream(image, motion, [1, 1]),
        surface: image => surface(image, 30, 0.1), fine: image => surface(image, 2, 0.1),
    };
    export default class {
        static test = 'out uneven:number[] reach:number[]';
        execute() {
            const seen = image => pixelsAs(image, 'rgba16f'), still = seen(glass);
            const uneven = Object.values(kinds).map(blur => seen(blur(glass)).reduce((most, n, i) => Math.max(most, Math.abs(n - still[i])), 0));
            const reach = Object.values(kinds).map(blur => {
                const soft = seen(blur(spot)), row = Array.from({ length: width }, (_, x) => soft[4 * (width * 50 + x) + 3]);
                return row.filter(n => n > Math.max(...row) / 2).length;
            });
            return [{ uneven, reach }];
        }
    };";

const HEAP: &str = "
    import { texture } from '@gemma/core/internal.ts';
    import { budget, fromRecord, onTheirWay } from 'ROOT/libraries/graphics/pass.ts';
    budget.card = 1 << 30;
    const heap = [0, 1, 2].map(n => fromRecord(texture(), { width: 2000, height: 1500, data: new Uint8Array(12e6).fill(n) }));
    export default class {
        static test = 'out waiting:number heap:texture[]';
        execute() { return [{ waiting: onTheirWay(heap).size, heap }]; }
    };";

const LARGE: &str = "
    import { texture } from '@gemma/core/internal.ts';
    import { budget, compute, fromRecord } from 'ROOT/libraries/graphics/pass.ts';
    const photo = () => fromRecord(texture(), { width: 2048, height: 2048, data: new Uint8Array(16 << 20).fill(255) }), [drawn, merged] = [photo(), photo()];
    const code = value => `@group(0) @binding(0) var seen: texture_storage_2d<r32float, write>;
        ${value}
        @compute @workgroup_size(8, 8) fn main() { textureStore(seen, vec2u(0), seenAt()); }`;
    const small = code(`@group(0) @binding(1) var smoothly: sampler;
        @group(0) @binding(2) var photo: texture_2d<f32>;
        fn seenAt() -> vec4f { return textureSampleLevel(photo, smoothly, vec2f(0.5), 5.0); }`);
    const plain = code(`@group(0) @binding(1) var photo: texture_2d<f32>;
        fn seenAt() -> vec4f { return textureLoad(photo, vec2u(9), 0) / f32(textureNumLevels(photo)); }`);
    const seen = (image, code, more) => compute({ width: 8, height: 8, images: [image], targets: { seen: 'r32f' }, code, ...more }).seen.data[0];
    export default class {
        static test = 'out seen:number[] taken:number';
        execute() {
            const first = seen(drawn, small, { mipmaps: true }), { taken } = budget;
            return [{ taken: taken / 2 ** 20, seen: [first, seen(drawn, plain), ...Array.from({ length: 4 }, () => seen(merged, plain, { once: true })), seen(merged, small, { mipmaps: true })] }];
        }
    };";

const OPEN: &str = "
    import { pass } from 'ROOT/libraries/graphics/index.ts';
    import { texture } from '@gemma/core/internal.ts';
    import { fromRecord, kindOf, later, levelsOf } from 'ROOT/libraries/graphics/pass.ts';
    const size = { width: 4, height: 2 }, made = globalThis.made = [];
    const kinds = { rgba8: [Uint8Array, 32], r8: [Uint8Array, 8], rgba16f: [Float16Array, 32], r32f: [Float32Array, 8], rg32f: [Float32Array, 16] };
    export default class {
        kind = 'r8';
        static test = 'fields kind:string; in kind; out image:texture';
        execute([{ kind }]) {
            const [List, length] = kinds[kind], image = fromRecord(texture(), { ...size, data: () => {
                made.push(kind);
                return new List(length).fill(1);
            } });
            const code = right => `input image: texture;\nfn draw(at: vec2f) -> vec4f { return textureLoad(image, vec2i(at), 0) * 0.0 + ${right ? 1 : 0}.0; }`;
            return [{ image: levelsOf(later(size, [image], () => pass(code(kindOf(image) === kind), { image }).image)) }];
        }
    };";
const MOVING: &str = "
    import { pass } from 'ROOT/libraries/graphics/index.ts';
    const code = `input image: texture;\nfn draw(at: vec2f) -> vec4f { return textureLoad(image, vec2i(at), 0); }`;
    export default class {
        static test = 'out image:texture';
        execute() {
            const now = performance.now();
            return [pass(code, { image: { width: 1, height: 1, data: () => Uint8Array.of(now, 0, 0, 255) } })];
        }
    };";
const THERE: &str = "
    import { pass } from 'ROOT/libraries/graphics/index.ts';
    const code = `input image: texture;\nfn draw(at: vec2f) -> vec4f { return look(image, at); }`;
    export default class {
        static test = 'out light:number[] back:number[] shown:number[]';
        execute() {
            const { image } = pass(`fn draw(at: vec2f) -> vec4f { return vec4f(0.5, 0, 0, 0.5); }`, { size: [1, 1] });
            const light = image.data, back = pass(code, { image: { width: 1, height: 1, data: Float16Array.of(0.5, 0, 0, 0.5) } }).image.data;
            return [{ light, back, shown: glance(image).data }];
        }
    };";
const TALLY: &str = "export default class { static test = 'out made:string'; execute() { return [{ made: made.join() }]; } };";

async fn library(kinds: &[&str]) -> Option<Engine> {
    if !graphics() {
        return None;
    }
    let mut engine = Engine::new().unwrap();
    for (kind, source) in [
        ("flat", FLAT),
        ("sum", SUM),
        ("scale", SCALE),
        ("gray", GRAY),
        ("levels", LEVELS),
        ("trail", TRAIL),
        ("view", VIEW),
        ("reader", READER),
        ("swell", SWELL),
        ("points", POINTS),
        ("torn", TORN),
        ("stage", STAGE),
        ("crowd", CROWD),
        ("empty", EMPTY),
    ] {
        let source = source.replace("ROOT", env!("GEMMA_TEST_ROOT"));
        engine.fixture(kind, source).unwrap();
    }
    for kind in kinds {
        engine.register(kind, library_node(kind)).await.unwrap();
    }
    let probe = graph(json!({"flat":{"kind":"flat"}}));
    let mut plan = engine.compile(&probe).unwrap();
    plan.run().unwrap();
    let image = plan.read_buffer("flat", "image", None);
    drop(plan);
    match image {
        Ok(_) => Some(engine),
        Err(error) => needs_graphics(error),
    }
}

#[tokio::test]
async fn a_pass_reports_light_beyond_the_half_float_range() {
    let Some(mut engine) = library(&[]).await else {
        return;
    };
    for value in [65504i32, 65505, -70000] {
        let graph = graph(json!({"shine":{"kind":"flat","values":{"color":[0,value,0,1]}}}));
        let mut plan = engine.compile(&graph).unwrap();
        plan.run().unwrap();
        let MediaBuffer::F32(data) = plan.read_buffer("shine", "image", Some("rgba16f")).unwrap()
        else {
            panic!()
        };
        assert_eq!(data[1], value.clamp(-65504, 65504) as f32);
        plan.finish().unwrap();
        let warning = plan
            .warned()
            .into_iter()
            .any(|(node, message)| node == "shine" && message.contains("65,504"));
        assert_eq!(warning, value.abs() > 65504);
    }
}

fn first(buffer: MediaBuffer) -> [u8; 4] {
    let MediaBuffer::Bytes(bytes) = buffer else {
        panic!("expected bytes")
    };
    bytes[..4].try_into().unwrap()
}

fn covered(picture: MediaBuffer, width: usize) -> Vec<String> {
    let MediaBuffer::Bytes(bytes) = picture else {
        panic!("expected bytes")
    };
    let mark = |c: &[u8]| if c[3] == 255 { '#' } else { '.' };
    let rows = bytes.chunks(4 * width);
    rows.map(|row| row.chunks(4).map(mark).collect()).collect()
}

fn shader_error(live: &mut LiveGraph, text: &str) -> Option<(String, Option<(usize, usize)>)> {
    until(|| match live.compile_wgsl("shader", text).unwrap() {
        Poll::Ready(result) => Ok(result.map(|error| (error.message, error.place))),
        Poll::Pending => Err("shader compilation"),
    })
}

#[tokio::test]
async fn a_pass_reads_an_empty_picture_as_transparent() {
    let Some(mut engine) = library(&["shader"]).await else {
        return;
    };
    let nodes = json!({
        "flat":{"kind":"flat","values":{"color":[0.0331,0.1329,0.3185,1]}},
        "empty":{"kind":"empty"},
        "sum":{"kind":"sum","inputs":{"a":"empty.image","b":"flat.image"}}
    });
    let g = graph(nodes);
    let mut plan = engine.compile(&g).unwrap();
    plan.run().unwrap();
    let image = plan.read_buffer("sum", "image", None).unwrap();
    assert_eq!(first(image), [51, 102, 153, 255]);
}

#[tokio::test]
async fn shader_parameters_use_their_names_and_reject_the_wrong_value_on_its_row() {
    let Some(mut engine) = library(&["shader"]).await else {
        return;
    };
    let source = r#"input gain: f32 = 0.25; input mask: texture, "Where to draw."; input data: array<f32>; input enabled: bool = true;
output amount: f32, "The gain.";
fn draw(at: vec2f) -> vec4f { amount = gain; return vec4f(gain, f32(dataCount), 0, 1); }"#;
    let settings = json!({"source":source, "size":[2,2], "gain":0.5});
    let single = graph(json!({"code":{"kind":"shader", "values":settings}}));
    let specs = engine.check(&single).unwrap();
    let spec = &specs["code"];
    assert_eq!(
        spec.inputs.keys().map(String::as_str).collect::<Vec<_>>(),
        ["image", "gain", "data", "enabled", "size"]
    );
    assert_eq!(spec.words(true, "image"), Some("Where to draw."));
    assert_eq!(spec.words(false, "extras0"), Some("The gain."));
    let both =
        format!(r#"input under: texture; input image: texture, "The foreground."; {source}"#);
    let specs = engine
        .check(&graph(
            json!({"code":{"kind":"shader", "values":{"source":both}}}),
        ))
        .unwrap();
    assert_eq!(specs["code"].words(true, "image"), Some("The foreground."));
    assert!(specs["code"].inputs.contains_key("under"));
    let settings = serde_json::from_value(settings).unwrap();
    for (inputs, gap) in [
        (json!({}), false),
        (json!({"data":[1,2,3],"gain":0.75}), false),
        (json!({"gain":null}), true),
        (json!({"enabled":12}), true),
        (json!({"data":[1,"bad"]}), true),
    ] {
        let inputs = serde_json::from_value(inputs).unwrap();
        let result = engine.execute("shader", &settings, &inputs).unwrap();
        assert_eq!(result["image"][0].is_null(), gap, "{inputs:?}");
    }
    engine
        .fixture(
            "lists",
            "export default class {
                static test = 'out data:unknown[]';
                execute() { return [[1], [{ n: 2 }], [3]].map(data => ({ data })); }
            }",
        )
        .unwrap();
    let mut plan = engine
        .compile(&graph(json!({
            "lists": {"kind":"lists"},
            "code": {"kind":"shader", "values":settings, "inputs":{"data":"lists.data"}}
        })))
        .unwrap();
    let values = plan.run().unwrap();
    let images = values["code"]["image"].as_array().unwrap();
    assert_eq!(
        images.iter().map(Value::is_null).collect::<Vec<_>>(),
        [false, true, false]
    );
    assert!(
        plan.warned()
            .iter()
            .any(|(_, message)| message.contains("Item 2: data[0] has to be a number"))
    );
}

#[tokio::test]
async fn a_shader_shows_the_bad_line_and_keeps_running_the_last_program_in_a_show() {
    let Some(engine) = library(&["shader"]).await else {
        return;
    };
    let color = "input red: f32 = 1;\nfn draw(at: vec2f) -> vec4f { return vec4f(red, 0, 0, 1); }";
    let nodes = graph(json!({"shader":{"kind":"shader","values":{"source":color}}}));
    let mut live = engine.live(&nodes).unwrap();
    live.perform(true).unwrap();
    let ids = ["shader".to_owned()];
    live.step().unwrap();
    live.refresh(&ids).unwrap();
    let broken = color.replace("red, 0", "oops, 0").replace("= 1", "");
    for bad in [&broken[..], "input invalid;", "input error: f32 = 0;"] {
        assert!(shader_error(&mut live, bad).is_some());
        live.step().unwrap();
        live.refresh(&ids).unwrap();
        assert_eq!(live.interfaces()["shader"].config["source"], color);
        assert_eq!(
            first(live.read_buffer("shader", "image", None).unwrap()),
            [255, 0, 0, 255]
        );
    }
    let code = "input image: texture;\ninput gain: f32 = 1;\n\nfn draw(at: vec2f) -> vec4f {\n  let ü = gain; return look(image, at) * ü;\n}";
    let level = code.replace("texture", "map = 0.5");
    for code in [code, &level] {
        assert_eq!(shader_error(&mut live, code), None);
    }
    let noted = "/* ü */ input image: texture; input gain :f32=1,0 to 2 px,\"One; /* two */\"; // name Wrong;\n/* input never: f32;\n/* gemma */ name Never; */\ninput rows: array< vec2f >;\ninput distance: f32;\nfn draw(at: vec2f) -> vec4f { return look(image, at) * gain; }";
    assert_eq!(shader_error(&mut live, noted), None);
    for (right, wrong, line, column, word) in [
        ("* ü", "* u", 5, 42, "'u'"),
        ("* ü;\n}", "* ü;", 5, 44, "'}'"),
        ("input gain", "input image", 2, 1, "image is there twice"),
        ("input gain", "/* ü */ input look", 2, 9, "look is taken"),
        ("gain", "max", 2, 1, "max is taken"),
        ("gain", "error", 2, 1, "error is taken"),
        ("input gain", "input gemmaGain", 2, 1, "kept for Gemma"),
        ("input gain", "input 2nd", 2, 1, "2nd can't be a name"),
        ("gain: f32", "gain: flat", 2, 1, "no type flat for"),
        ("gain: f32", "gain: f32px", 2, 1, "no type f32px for"),
        (
            "gain: f32",
            "gain: constructor",
            2,
            1,
            "no type constructor for",
        ),
        ("= 1;", "= one;", 2, 1, "can't be the first value"),
        ("= 1;", "= 1", 2, 1, "needs a ;"),
        (
            "input gain: f32 = 1",
            "output gain: f32 = 1",
            2,
            1,
            "An output has no first value",
        ),
        (
            "texture;",
            "texture = 1;",
            1,
            1,
            "texture has no first value",
        ),
        (
            "\n\n",
            "\ninput rows: array<f32>; input rowsCount: f32;\n",
            3,
            25,
            "rowsCount is there twice",
        ),
        (
            "\n\n",
            "\noutput a: texture; output b: texture;\noutput c: vec2f; output d: f32;\n",
            4,
            18,
            "too much room",
        ),
        ("ü = gain", "gemmaGain = gain", 5, 7, "kept for Gemma"),
    ] {
        let (message, place) = shader_error(&mut live, &code.replace(right, wrong)).unwrap();
        assert!(message.contains(word), "{message}");
        assert_eq!(place, Some((line, column)), "{message}");
    }
    let (message, place) = shader_error(&mut live, &code.replace("draw", "drawn")).unwrap();
    assert!(message.starts_with("Expected fn draw"), "{message}");
    assert_eq!(place, None);
}

#[tokio::test]
async fn a_pass_takes_every_input_by_its_name_and_says_what_it_cannot_take() {
    let Some(mut engine) = library(&[]).await else {
        return;
    };
    let source = KINDS.replace("ROOT", env!("GEMMA_TEST_ROOT"));
    engine.fixture("kinds", source).unwrap();
    let nodes = graph(json!({"kinds":{"kind":"kinds"}}));
    let values = engine.compile(&nodes).unwrap().run().unwrap();
    let results = &values["kinds"];
    assert_eq!(
        results["seen"][0],
        json!([
            3, 1, 1, 5, 0.5, 7, 6, 0, 0, 1, 3, 2, 3, 0, 0, 4, 2, 1, 8, 14, 0.5
        ])
    );
    let wanted = [
        "factor has to be a number",
        "turns has to be a whole number of at most 32 bits",
        "way has to be a vector with 2 numbers",
        "spots has to be a list of vectors with 3 numbers",
        "spots[1] has to be a vector with 3 numbers",
        "white has to be a texture",
        "size has to be [width, height]",
        "null",
        "null",
    ];
    assert_eq!(results["faults"][0], json!(wanted));
}

#[tokio::test]
async fn a_pass_reads_and_writes_light_whatever_its_picture_holds() {
    let Some(mut engine) = library(&[]).await else {
        return;
    };
    let nodes = json!({
        "flat":{"kind":"flat","values":{"color":[0.0331,0.1329,0.3185,1]}},
        "dim":{"kind":"scale","values":{"factor":0.002},"inputs":{"image":"flat.image"}},
        "lit":{"kind":"scale","values":{"factor":1000},"inputs":{"image":"dim.image"}},
        "mask":{"kind":"gray","values":{"level":51}},
        "half":{"kind":"scale","values":{"factor":2},"inputs":{"image":"mask.image"}},
        "depth":{"kind":"gray","values":{"format":"r32f","level":4000}},
        "near":{"kind":"scale","values":{"factor":0.0001},"inputs":{"image":"depth.image"}},
        "own":{"kind":"gray","values":{"format":"rgba16f","level":1}},
        "low":{"kind":"scale","values":{"factor":0.2},"inputs":{"image":"own.image"}},
        "levels":{"kind":"levels"},
        "same":{"kind":"scale","inputs":{"image":"levels.image"}}
    });
    let mut plan = engine.compile(&graph(nodes)).unwrap();
    plan.run().unwrap();
    let mut read = |node| first(plan.read_buffer(node, "image", None).unwrap());
    let mut check = |node, expected: [u8; 4]| {
        let found = read(node);
        let near = found.iter().zip(expected).all(|(a, b)| a.abs_diff(b) < 2);
        assert!(near, "{node}: {found:?}, not {expected:?}");
    };
    check("lit", [73, 141, 209, 255]);
    check("half", [170, 170, 170, 255]);
    check("near", [170, 170, 170, 255]);
    check("low", [124, 124, 124, 255]);
    let mut whole = |node| plan.read_buffer(node, "image", None).unwrap();
    assert_eq!(whole("same"), whole("levels"));
}

#[tokio::test]
async fn light_comes_off_the_card_and_goes_back_unchanged() {
    let Some(mut engine) = library(&[]).await else {
        return;
    };
    let source = THERE.replace("ROOT", env!("GEMMA_TEST_ROOT"));
    engine.fixture("there", source).unwrap();
    let nodes = graph(json!({"there": {"kind": "there"}}));
    let results = engine.compile(&nodes).unwrap().run().unwrap();
    let light = json!([0.5, 0, 0, 0.5]);
    let wanted = json!({"light": [light], "back": [light], "shown": [[255, 0, 0, 128]]});
    assert_eq!(json!(results["there"]), wanted);
}

#[tokio::test]
async fn a_blur_is_as_wide_as_its_radius_however_small_its_copies() {
    let Some(mut engine) = library(&[]).await else {
        return;
    };
    let source = LINE
        .replace("ROOT", env!("GEMMA_TEST_ROOT"))
        .replace("BLUR", &node_path("blur"));
    engine.fixture("line", source).unwrap();
    let nodes = graph(json!({"line":{"kind":"line"}}));
    let mut live = engine.live(&nodes).unwrap();
    let radii: Vec<f64> = until(|| {
        live.step().unwrap();
        live.refresh(&["line".into()]).unwrap();
        serde_json::from_value(live.results()["line"]["radii"][0].clone())
    });
    for (radius, wanted) in radii.iter().zip([2., 6., 40., 130.]) {
        assert!((radius / wanted - 1.).abs() < 0.01, "{radii:?}");
    }
}

#[tokio::test]
async fn every_kind_of_blur_keeps_an_even_picture_and_reaches_as_far_as_it_says() {
    let Some(mut engine) = library(&[]).await else {
        return;
    };
    let source = BLURS.replace("ROOT", env!("GEMMA_TEST_ROOT"));
    engine.fixture("blurs", source).unwrap();
    let nodes = graph(json!({"blurs":{"kind":"blurs"}}));
    let mut live = engine.live(&nodes).unwrap();
    let [uneven, reaches]: [Vec<f64>; 2] = until(|| {
        live.step().unwrap();
        live.refresh(&["blurs".into()]).unwrap();
        let results = &live.results()["blurs"];
        serde_json::from_value(json!([results["uneven"][0], results["reach"][0]]))
    });
    assert!(uneven.iter().all(|n| *n < 0.004), "{uneven:?}");
    for (reach, wanted) in reaches.iter().zip([60., 60., 60., 60., 12., 12.]) {
        assert!((reach - wanted).abs() <= 3., "{reaches:?}");
    }
}

#[tokio::test]
async fn a_resized_picture_lies_where_it_is_aligned() {
    let Some(mut engine) = library(&["resize"]).await else {
        return;
    };
    let nodes = json!({
        "flat":{"kind":"flat","values":{"color":[1,0,0,1]}},
        "whole":{"kind":"resize","values":{"size":[8,8],"align":[0,1]},"inputs":{"image":"flat.image"}},
        "fill":{"kind":"resize","values":{"fit":"Fill","size":[3,3]},"inputs":{"image":"flat.image"}},
        "keep":{"kind":"resize","values":{"fit":"Keep","size":[6,4],"align":[1,-1]},"inputs":{"image":"flat.image"}}
    });
    let mut plan = engine.compile(&graph(nodes)).unwrap();
    plan.run().unwrap();
    let mut covered = |node, width| covered(plan.read_buffer(node, "image", None).unwrap(), width);
    assert_eq!(
        covered("whole", 8),
        [["########"; 4], ["........"; 4]].concat()
    );
    assert_eq!(covered("fill", 3), ["###"; 3]);
    assert_eq!(covered("keep", 6), ["......", "......", "..####", "..####"]);
}

#[tokio::test]
async fn a_picture_lies_where_the_points_of_its_mesh_are() {
    let Some(mut engine) = library(&["mesh-warp"]).await else {
        return;
    };
    let points = json!([[-2, 4], [1, 4], [4, 4], [-2, -2], [1, -2], [4, -2]]);
    let nodes = json!({
        "flat":{"kind":"flat","values":{"color":[1,0,0,1],"size":[8,8]}},
        "mesh":{"kind":"mesh-warp","values":{"grid":[3,2],"points":points},"inputs":{"image":"flat.image"}}
    });
    let g = graph(nodes);
    let mut plan = engine.compile(&g).unwrap();
    plan.run().unwrap();
    let picture = plan.read_buffer("mesh", "image", None).unwrap();
    let rows = [["..######"; 6].as_slice(), &["........"; 2]].concat();
    assert_eq!(covered(picture, 8), rows);
}

#[tokio::test]
async fn a_gradient_is_as_long_as_its_scale_around_its_position() {
    let Some(mut engine) = library(&["gradient"]).await else {
        return;
    };
    let sizes = json!({"size": [2, 4], "position": [0, -1], "rotation": -90, "scale": 0.5});
    let nodes = json!({"fade":{"kind":"gradient","values":sizes}});
    let mut plan = engine.compile(&graph(nodes)).unwrap();
    plan.run().unwrap();
    let MediaBuffer::Bytes(bytes) = plan.read_buffer("fade", "image", None).unwrap() else {
        panic!("expected bytes")
    };
    let rows: Vec<u8> = bytes.chunks(8).map(|row| row[0]).collect();
    assert_eq!(rows, [0, 0, 64, 191]);
}

#[tokio::test]
async fn a_removed_color_leaves_the_color_in_front_of_it() {
    let Some(mut engine) = library(&["remove-color"]).await else {
        return;
    };
    let share = |light: [f64; 3]| json!({"color": [light[0], light[1], light[2], 1]});
    let nodes = json!({
        "screen":{"kind":"flat","values":share([0., 0.448, 0.051])},
        "edge":{"kind":"flat","values":share([0.5, 0.724, 0.5255])},
        "front":{"kind":"flat","values":share([1., 1., 0.])},
        "a":{"kind":"remove-color","values":{"tolerance":0,"softness":1},"inputs":{"image":"screen.image"}},
        "b":{"kind":"remove-color","values":{"tolerance":0,"softness":1},"inputs":{"image":"edge.image"}},
        "c":{"kind":"remove-color","values":{"tolerance":0,"softness":1},"inputs":{"image":"front.image"}}
    });
    let mut plan = engine.compile(&graph(nodes)).unwrap();
    plan.run().unwrap();
    let found = ["a", "b", "c"].map(|node| first(plan.read_buffer(node, "image", None).unwrap()));
    for (found, expected) in found
        .iter()
        .zip([[0; 4], [255, 255, 255, 128], [255, 255, 0, 255]])
    {
        let near = found.iter().zip(expected).all(|(a, b)| a.abs_diff(b) < 6);
        assert!(near, "{found:?}, not {expected:?}");
    }
}

#[tokio::test]
async fn transformed_pictures_move_like_drawings() {
    let Some(mut engine) = library(&["transform-image"]).await else {
        return;
    };
    let placed = |x: [f64; 2], y: [f64; 2], origin: [f64; 2]| json!({"transform": {"x": x, "y": y, "origin": origin}});
    let nodes = json!({
        "flat":{"kind":"flat","values":{"color":[1,0,0,1],"size":[6,4]}},
        "moved":{"kind":"transform-image","values":placed([1., 0.], [0., 1.], [2., 1.]),"inputs":{"image":"flat.image"}},
        "turned":{"kind":"transform-image","values":placed([0., 1.], [-1., 0.], [1., 0.]),"inputs":{"image":"flat.image"}}
    });
    let mut plan = engine.compile(&graph(nodes)).unwrap();
    plan.run().unwrap();
    let mut covered = |node| covered(plan.read_buffer(node, "image", None).unwrap(), 6);
    assert_eq!(covered("moved"), ["..####", "..####", "..####", "......"]);
    assert_eq!(covered("turned"), ["..####"; 4]);
}

#[tokio::test]
async fn an_answer_of_the_card_says_whether_a_new_try_can_help() {
    let prelude = include_str!("../src/prelude.ts");
    let mut engine = Engine::for_editor(prelude, Duration::from_secs(5)).unwrap();
    engine.fixture("answers", ANSWERS).unwrap();
    let nodes = graph(json!({"answers":{"kind":"answers"}}));
    let mut live = engine.live(&nodes).unwrap();
    live.refresh(&["answers".into()]).unwrap();
    assert_eq!(
        live.results()["answers"]["text"][0],
        "true,false,torn,crowded,late"
    );
}

async fn motion_of(stage: &str) -> Option<[MediaBuffer; 2]> {
    let engine = library(&["motion-map"]).await?;
    let nodes = json!({
        "stage":{"kind":stage},
        "motion":{"kind":"motion-map","inputs":{"scene":"stage.scene"}}
    });
    let mut live = engine.live(&graph(nodes)).unwrap();
    for _ in 0..3 {
        live.step().unwrap();
        assert!(live.errors().is_empty(), "{:?}", live.errors());
    }
    live.refresh(&["motion".into()]).unwrap();
    let mut read = |port, format| live.read_buffer("motion", port, Some(format)).unwrap();
    Some([read("motionMap", "rg32f"), read("seenBefore", "r32f")])
}

#[tokio::test]
async fn a_motion_map_follows_objects_and_leaves_out_what_was_hidden() {
    let Some([motion, seen]) = motion_of("stage").await else {
        return;
    };
    let moved = [
        [0.; 2],
        [-1., 0.],
        [-1., 0.],
        [0.; 2],
        [0.; 2],
        [0.; 2],
        [0.; 2],
        [0.; 2],
    ];
    assert_eq!(motion, MediaBuffer::F32(moved.concat()));
    let known = vec![0., 1., 1., 0., 1., 1., 1., 0.];
    assert_eq!(seen, MediaBuffer::F32(known));
}

#[tokio::test]
async fn a_motion_map_follows_each_copy_by_its_number() {
    let Some([motion, seen]) = motion_of("crowd").await else {
        return;
    };
    let (mut moved, mut known) = (vec![0.; 16], vec![0.; 8]);
    (moved[10], known[5]) = (-1., 1.);
    assert_eq!(motion, MediaBuffer::F32(moved));
    assert_eq!(seen, MediaBuffer::F32(known));
}

#[tokio::test]
async fn pictures_that_no_longer_fit_on_the_card_wait_in_main_memory() {
    let Some(engine) = library(&["delay"]).await else {
        return;
    };
    let nodes = json!({
        "trail":{"kind":"trail"},
        "delay":{"kind":"delay","values":{"delay":0.5},"inputs":{"value":"trail.image"}},
        "swell":{"kind":"swell"},
        "late":{"kind":"delay","values":{"delay":0.5},"inputs":{"value":"swell.mesh"}}
    });
    let g = graph(nodes);
    let mut live = engine.live(&g).unwrap();
    for tick in 1..100 {
        live.step().unwrap();
        assert!(live.errors().is_empty(), "{tick}: {:?}", live.errors());
    }
    let ids = ["trail", "delay", "swell", "late"].map(String::from);
    live.refresh(&ids).unwrap();
    let old = first(live.read_buffer("delay", "value", None).unwrap());
    let new = first(live.read_buffer("trail", "image", None).unwrap());
    assert_eq!((old, new), ([110, 0, 0, 255], [168, 0, 0, 255]));
    for (node, port, grown) in [("late", "value", 40.), ("swell", "mesh", 100.)] {
        let points = live.read_buffer(node, port, Some("position")).unwrap();
        assert_eq!(points, MediaBuffer::F32(vec![grown; 9]), "{node}");
    }
    let dots = json!(live.results()["swell"]["dots"][0]);
    assert_eq!(dots[2]["position"].to_string(), "[100,100,100]");
    let taken = live.results()["trail"]["taken"][0].as_u64().unwrap();
    assert!((8 << 20..=16 << 20).contains(&taken), "{taken}");
}

struct Narrow {
    folder: tempfile::TempDir,
    live: LiveGraph,
    presenter: Presenter,
}

impl Narrow {
    async fn new(turns: &[(&str, &str, u32)]) -> Self {
        let folder = tempfile::tempdir().unwrap();
        let dir = folder.path().to_str().unwrap().replace('\\', "/");
        let whole = |text: &str| {
            text.replace("ROOT", env!("GEMMA_TEST_ROOT"))
                .replace("DIR", &dir)
        };
        let worker = "import './narrow.js'; import 'ROOT/libraries/graphics/pass-worker.ts';";
        for (name, text) in [("narrow", NARROW), ("door", DOOR), ("worker", worker)] {
            let file = folder.path().join(name).with_extension("js");
            write(file, whole(text)).unwrap();
        }
        let mut engine = Engine::new().unwrap();
        engine.fixture("photo", PHOTO).unwrap();
        engine.fixture("turns", whole(TURNS)).unwrap();
        engine.fixture("again", whole(AGAIN)).unwrap();
        let mut nodes = json!({"photo": {"kind": "photo"}});
        for (id, from, times) in turns {
            nodes[id] = json!({"kind": "turns", "values": {"times": times}, "inputs": {"image": format!("{from}.image")}});
        }
        Self {
            live: engine.live(&graph(nodes)).unwrap(),
            presenter: Presenter::default(),
            folder,
        }
    }

    fn shows(&mut self, places: u32, ids: &[&str], texts: Value, errors: Value) {
        write(self.folder.path().join("places"), places.to_string()).unwrap();
        let ids: Vec<_> = ids.iter().map(|id| (*id).to_owned()).collect();
        let (mut shown, wanted) = (json!({}), json!([texts, errors]));
        until(|| {
            self.live.step().unwrap();
            let draw = self.live.prepare_frame(&ids, None, false);
            let frame = draw(&mut self.presenter).unwrap();
            for (id, card) in &frame.displays {
                let card: Value = serde_json::from_str(card.get()).unwrap();
                shown[id] = card["card"]["root"]["text"].clone();
            }
            let now = json!([shown, frame.errors]);
            if now == wanted { Ok(()) } else { Err(now) }
        });
    }
}

const CROWDED: &str = "The graphics card has too little free memory for this picture.";

#[tokio::test]
async fn a_picture_without_room_says_so_at_one_node_and_comes_once_there_is_room() {
    if !graphics() {
        return;
    }
    let mut card = Narrow::new(&[("a", "photo", 1), ("b", "a", 1), ("c", "b", 1)]).await;
    let (all, nothing) = (["a", "b", "c"], "nothing");
    let [a, b, c] = ["0,255,0,255", "0,0,255,255", "255,0,0,255"];
    card.shows(
        1,
        &all,
        json!({"a": CROWDED, "b": nothing, "c": nothing}),
        json!({}),
    );
    card.shows(1, &["c"], json!({"c": nothing}), json!({"a": CROWDED}));
    card.shows(3, &all, json!({"a": a, "b": b, "c": CROWDED}), json!({}));
    card.shows(4, &all, json!({"a": a, "b": b, "c": c}), json!({}));
    let nodes = json!({"again":{"kind":"again"}});
    card.live.update(&graph(nodes)).unwrap();
    card.live.refresh(&["again".into()]).unwrap();
    assert_eq!(card.live.results()["again"]["text"][0], "crowded,255");
}

#[tokio::test]
async fn a_long_chain_leaves_the_photo_to_the_next_picture() {
    if !graphics() {
        return;
    }
    let mut card = Narrow::new(&[("long", "photo", 7), ("short", "photo", 1)]).await;
    let turned = "0,255,0,255";
    card.shows(
        99,
        &["long", "short"],
        json!({"long": turned, "short": turned}),
        json!({}),
    );
}

#[tokio::test]
async fn a_picture_of_an_open_kind_is_made_once_and_only_for_a_look() {
    let Some(mut engine) = library(&[]).await else {
        return;
    };
    let open = OPEN.replace("ROOT", env!("GEMMA_TEST_ROOT"));
    engine.fixture("open", open).unwrap();
    engine.fixture("tally", TALLY).unwrap();
    let kinds = ["rgba8", "r8", "rgba16f", "r32f", "rg32f"];
    let tally = json!({"tally": {"kind": "tally"}});
    let mut nodes = tally.clone();
    for kind in kinds {
        nodes[kind] = json!({"kind": "open", "values": {"kind": kind}});
    }
    let mut plan = engine.compile(&graph(nodes)).unwrap();
    assert_eq!(plan.run().unwrap()["tally"]["made"][0], "");
    for _ in 0..2 {
        for kind in kinds {
            let image = plan.read_buffer(kind, "image", None).unwrap();
            assert_eq!(first(image), [255; 4], "{kind}");
        }
    }
    drop(plan);
    let after = engine.compile(&graph(tally)).unwrap().run();
    assert_eq!(after.unwrap()["tally"]["made"][0], kinds.join(","));
}

#[tokio::test]
async fn a_picture_made_of_one_that_asks_for_the_time_moves() {
    let Some(mut engine) = library(&[]).await else {
        return;
    };
    let source = MOVING.replace("ROOT", env!("GEMMA_TEST_ROOT"));
    engine.fixture("moving", source).unwrap();
    let nodes = graph(json!({"moving":{"kind":"moving"}}));
    let mut plan = engine.compile(&nodes).unwrap();
    for at in [0, 50, 100, 200] {
        plan.run_at(Duration::from_millis(at.into())).unwrap();
        let image = plan.read_buffer("moving", "image", None).unwrap();
        assert_eq!(first(image)[0], at);
    }
}

#[tokio::test]
async fn the_waiting_count_falls_by_one_live_and_is_zero_in_exports() {
    let Some(mut engine) = library(&[]).await else {
        return;
    };
    let heap = HEAP.replace("ROOT", env!("GEMMA_TEST_ROOT"));
    engine.fixture("heap", heap).unwrap();
    let nodes = graph(json!({"heap":{"kind":"heap"}}));
    let export = engine.compile(&nodes).unwrap().run().unwrap();
    assert_eq!(export["heap"]["waiting"][0], 0);
    let mut live = engine.live(&nodes).unwrap();
    for expected in [2, 1, 0] {
        until(|| {
            live.refresh(&["heap".into()]).unwrap();
            let waiting = &live.results()["heap"]["waiting"][0];
            if *waiting == expected + 1 {
                return false;
            }
            assert_eq!(*waiting, expected);
            true
        });
    }
}

#[tokio::test]
async fn a_large_picture_is_on_the_card_once_and_comes_back_when_it_is_needed_again() {
    let Some(mut engine) = library(&[]).await else {
        return;
    };
    let large = LARGE.replace("ROOT", env!("GEMMA_TEST_ROOT"));
    engine.fixture("large", large).unwrap();
    let nodes = graph(json!({"large":{"kind":"large"}}));
    let made = engine.compile(&nodes).unwrap().run().unwrap();
    assert_eq!(made["large"]["seen"][0], json!([1, 1, 1, 1, 1, 1, 1]));
    assert!(made["large"]["taken"][0].as_f64().unwrap() < 40.);
}

#[tokio::test]
async fn a_card_shows_its_last_picture_until_the_next_one_has_arrived() {
    let Some(mut engine) = library(&[]).await else {
        return;
    };
    let source = VIEW.replace("ROOT", env!("GEMMA_TEST_ROOT"));
    engine.fixture("twin", source).unwrap();
    let painted = |kind: &str, color: Value, swaps: bool| {
        let nodes = json!({
            "flat":{"kind":"flat","values":{"color":color}},
            "view":{"kind":kind,"values":{"swaps":swaps},"inputs":{"image":"flat.image"}}
        });
        graph(nodes)
    };
    let (blue, red) = (json!([0.0331, 0.1329, 0.3185, 1]), json!([1, 0, 0, 1]));
    let mut live = engine.live(&painted("view", blue.clone(), false)).unwrap();
    let mut presenter = Presenter::default();
    let mut look = |live: &mut LiveGraph, last: [&str; 2], next: [&str; 2]| {
        live.step().unwrap();
        until(|| {
            let draw = live.prepare_frame(&["view".into()], None, false);
            let frame = draw(&mut presenter).unwrap();
            let card = frame
                .displays
                .get("view")
                .map_or("in nothing, out nothing", |card| card.get());
            for (last, next) in last.into_iter().zip(next) {
                let shown = card.contains(next) || frame.late && card.contains(last);
                assert!(shown, "{card}");
            }
            !frame.late
        });
    };
    let nothing = ["in nothing", "out nothing"];
    let same = ["in 51,102,153,255", "out 51,102,153,255"];
    let swapped = ["in 51,102,153,255", "out 153,102,51,255"];
    let other = ["in 255,0,0,255", "out 0,0,255,255"];
    look(&mut live, nothing, same);
    live.update(&painted("view", blue.clone(), true)).unwrap();
    look(&mut live, same, swapped);
    live.update(&painted("view", Value::Null, true)).unwrap();
    look(&mut live, nothing, nothing);
    live.update(&painted("view", red, true)).unwrap();
    look(&mut live, swapped, other);
    live.update(&painted("twin", blue, false)).unwrap();
    look(&mut live, nothing, same);
}

#[tokio::test]
async fn a_project_gets_its_cover_from_a_picture_that_never_rests() {
    let Some(mut engine) = library(&[]).await else {
        return;
    };
    let drift = "
        import { pass } from 'ROOT/libraries/graphics/index.ts';
        export default class {
            static test = 'out image:texture';
            execute() { return [pass(`input tick: f32;\nfn draw(at: vec2f) -> vec4f { return vec4f(fract((at + tick) / 64.0), 0, 1); }`, { size: [64, 64], tick: performance.now() })]; }
        };";
    let drift = drift.replace("ROOT", env!("GEMMA_TEST_ROOT"));
    engine.fixture("drift", drift).unwrap();
    let nodes = graph(json!({"drift":{"kind":"drift"}}));
    let mut live = engine.live(&nodes).unwrap();
    let cover = until(|| {
        live.step().unwrap();
        match live.picture(&["drift".into()]).unwrap() {
            Poll::Ready(cover) => Ok(cover.unwrap()),
            Poll::Pending => Err("a cover"),
        }
    });
    assert_eq!((cover.width, cover.height), (64, 64));
}

#[tokio::test]
async fn an_async_node_reads_a_picture_and_geometry_from_the_card() {
    let Some(engine) = library(&[]).await else {
        return;
    };
    let nodes = json!({
        "flat":{"kind":"flat","values":{"color":[0.0331,0.1329,0.3185,1]}},
        "good":{"kind":"reader","inputs":{"image":"flat.image"}},
        "torn":{"kind":"torn"},
        "bad":{"kind":"reader","inputs":{"image":"torn.image"}},
        "swell":{"kind":"swell"},
        "points":{"kind":"points","inputs":{"mesh":"swell.mesh","dots":"swell.dots"}}
    });
    let mut live = engine.live(&graph(nodes)).unwrap();
    live.step().unwrap();
    live.refresh_at(&["good", "bad", "points"].map(String::from), Duration::ZERO)
        .unwrap();
    assert_eq!(live.results()["good"]["text"][0], "51,102,153,255");
    assert_eq!(
        live.results()["points"]["text"][0],
        "1,1,1,1,1,1,1,1,1,1,1,1"
    );
    let errors = live.errors();
    assert!(
        !errors.contains_key("good") && errors["bad"].contains("torn"),
        "{errors:?}"
    );
}

struct Window(File);

impl Window {
    fn open(path: &Path) -> Self {
        let file = File::options().read(true).write(true).open(path).unwrap();
        std::fs::remove_file(path).unwrap();
        Self(file)
    }

    fn newest(&self) -> i32 {
        let mut cell = [0; 4];
        read_at(&self.0, &mut cell, 4).unwrap();
        i32::from_ne_bytes(cell)
    }

    fn ask(&self) {
        let seen = self.newest().to_ne_bytes();
        write_at(&self.0, &seen, 0).unwrap();
    }

    fn read(&self, number: i32) -> Option<[[[u8; 4]; 4]; 4]> {
        until(|| {
            let seen = self.newest() / 4;
            (seen == number).then_some(()).ok_or((seen, number))
        });
        let place = self.newest() as u64 % 4;
        (place < 3).then(|| {
            [0, 1, 2, 3].map(|row| {
                let mut pixels = [[0; 4]; 4];
                let at = 64 + 1024 * place + 256 * row;
                read_at(&self.0, pixels.as_flattened_mut(), at).unwrap();
                pixels
            })
        })
    }
}

#[tokio::test]
async fn a_window_gets_the_newest_whole_picture_once_it_asks() {
    let Some(mut engine) = library(&[]).await else {
        return;
    };
    engine
        .register("screen", library_node("screen"))
        .await
        .unwrap();
    let from = |kind: &str, config: Value| {
        let picture = json!({"kind": kind, "values": config});
        graph(
            json!({"picture": picture, "screen": {"kind": "screen", "inputs": {"image": "picture.image"}}}),
        )
    };
    let showing = |color: Value| from("flat", json!({ "color": color }));
    let framed =
        |color: [u8; 4]| Some([[0, 0, 0, 255], color, color, [0, 0, 0, 255]].map(|c| [c; 4]));
    let mut live = engine.live(&showing(json!([1, 0, 0, 1]))).unwrap();
    let size = json!({"screen": {"width": 4, "height": 4, "name": "Left"}});
    let window = Window::open(&live.windows(&size).unwrap()["screen"]);
    live.step().unwrap();
    let read = |number| window.read(number);
    assert_eq!(read(1), framed([255, 0, 0, 255]));
    if cfg!(target_os = "linux") {
        assert!(window.0.set_len(0).is_err());
    }
    for color in [json!([0, 1, 0, 1]), json!([0, 0, 0.0331, 0.5])] {
        live.update(&showing(color)).unwrap();
        live.refresh(&[]).unwrap();
    }
    window.ask();
    assert_eq!(read(2), framed([0, 0, 51, 255]));
    window.ask();
    for (broken, node) in [
        (from("torn", json!({})), "screen"),
        (showing(json!("red")), "picture"),
    ] {
        until(|| {
            live.update(&broken).unwrap();
            live.refresh(&["screen".into()]).unwrap();
            live.errors().keys().eq([node])
        });
    }
    live.update(&showing(json!([0, 1, 1, 1]))).unwrap();
    assert!(live.windows(&size).unwrap().is_empty());
    live.refresh(&[]).unwrap();
    assert_eq!(read(3), framed([0, 255, 255, 255]));
    live.update(&showing(Value::Null)).unwrap();
    live.refresh(&[]).unwrap();
    window.ask();
    assert_eq!(read(4), None);
    assert!(live.windows(&size).unwrap().is_empty());
    assert!(live.windows(&json!({})).unwrap().is_empty());
    assert_eq!(live.windows(&size).unwrap().len(), 1);
}

#[tokio::test]
async fn curves_bend_each_color_first_and_then_all_of_them() {
    let Some(mut engine) = library(&["curves"]).await else {
        return;
    };
    let lines = json!({
        "red": [[0, 0], [0.2, 0.6], [1, 1]], "all": [[0, 0], [0.4, 0.1], [0.6, 0.3], [1, 0.9]],
        "blue": [[1, 1], [0, 1]], "alpha": [[0, 0], [1, 0.8]],
    });
    let nodes = json!({
        "flat":{"kind":"flat","values":{"color":[0.0331,0.1329,0.3185,1]}},
        "curves":{"kind":"curves","values":lines,"inputs":{"image":"flat.image"}}
    });
    let mut plan = engine.compile(&graph(nodes)).unwrap();
    plan.run().unwrap();
    let image = plan.read_buffer("curves", "image", None).unwrap();
    let seen = first(image);
    for (found, wanted) in seen.into_iter().zip([77, 26, 230, 204]) {
        assert!(found.abs_diff(wanted) <= 1, "{seen:?}");
    }
}

#[tokio::test]
async fn thicken_moves_a_round_edge_by_its_amount() {
    let Some(mut engine) = library(&["thicken"]).await else {
        return;
    };
    let disc = "
    const side = 200, cover = i => Math.min(1, Math.max(0, 30.5 - Math.hypot(i % side - 99.5, (i / side | 0) - 99.5)));
    const image = { width: side, height: side, data: Uint8Array.from({ length: 4 * side * side }, (_, i) => 255 * cover(i >> 2)) };
    export default class { static test = 'out image:texture'; execute() { return [{ image }]; } };";
    engine.fixture("disc", disc).unwrap();
    for amount in [3.5, 20., 60., -10.] {
        let nodes = json!({
            "disc":{"kind":"disc"},
            "thicken":{"kind":"thicken","values":{"amount":amount},"inputs":{"image":"disc.image"}}
        });
        let mut plan = engine.compile(&graph(nodes)).unwrap();
        plan.run().unwrap();
        let picture = plan.read_buffer("thicken", "image", None).unwrap();
        let MediaBuffer::Bytes(bytes) = picture else {
            panic!("expected bytes")
        };
        let area: f64 = bytes.chunks(4).map(|c| f64::from(c[3]) / 255.).sum();
        let radius = (area / std::f64::consts::PI).sqrt();
        assert!((radius - 30. - amount).abs() < 0.25, "{amount}: {radius}");
    }
}
