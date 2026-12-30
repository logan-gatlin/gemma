import { afterAll, beforeAll, expect, test } from "bun:test";
import { resolve } from "node:path";
import { API } from "typescript/async";
import { NodeError, readNode } from "./index.ts";
import { programFor } from "./program.ts";

const examples = {
  fields: `import type {Percent, Seconds, Step, Span, Text, Names, Vector2, Address} from "@gemma/core";
    type Mode = "Slow" | "Medium" | "Fast";
    const speeds = ["Fast", "Medium", "Slow"] as const;
    export default class {
      constructor(public id: number | null = null, title?: string) {}
      private count = 0;
      active = new Set<string>();
      speed: typeof speeds[number] = "Fast";
      mode: Mode = "Slow";
      enabled: boolean & Names<["Off","On"]> = true;
      size: Vector2 & Names<["Width","Height"]> = [0,1];
      value: Percent & Step<0.1> & Span<0,1> = .4;
      gain: Percent<0> = 2;
      duration: Seconds<0,60> = 1;
      file: Address<".png","save"> = "";
      code: Text<"wgsl"> = "";
    }`,
  annotated: `import type {Address, Percent, Seconds} from "@gemma/core";
    export default class {
      inputs = 2;
      outputs = 1;
      level = 0.5;
      file = "";
      execute(rows: { level: Percent | null; file: Address<".txt"> | null }[]): { duration: Seconds | null }[] {return []}
    }`,
  clamp: `interface Input<T> {
      /** A value to limit.
       * @label Amount */
      value?: T | null;
      point?: unknown;
    }
    class Parent {
      value = 4;
      execute(rows: readonly Input<number>[]) {
        return rows.map(({value}) => value == null ? { result: null } : { result: value });
      }
      display(given: Input<number>) {}
    }
    export default class Clamp extends Parent {}`,
  find: `export default class Find {
      value = 0;
      execute<T extends string | number>(rows: {list: readonly (T|null)[] | null; value: T|null}[]) {
        return rows.map(({value}) => ({first:value}));
      }
    }`,
  generic: `type Sent<T> = { [K in "from" | "to"]: T | null };
    type Answer<T> = T extends string ? number : T extends boolean ? boolean : T;
    export default class Relay<T> {
      execute(rows: Sent<T>[]): { value: Answer<T>; inline: T extends string ? number : T extends boolean ? boolean : T; item: T | null }[] { return [] }
    }`,
  load: `import type {Sound, PictureSource} from "@gemma/core";
    export default class {
      async execute(rows: {sound: Sound | null}[]): Promise<{image: PictureSource | null; size: readonly [number,number]}[]> {return []}
    }`,
  progress: `import type {Several} from "@gemma/core";
    type In = { image: Several<number|null|undefined, 2> }[];
    type Out = { index: number }[];
    export default class {
      async *execute(rows:In): AsyncGenerator<Out,Out,In> {yield []; return []}
    }`,
  scene: `import type {Transform, Points, Vector3, Color, Mesh, Kind} from "@gemma/core";
    import type {Light, Thing, Lines, Scene} from "@gemma/scene/shapes.ts";
    import { type Drawing, type Path } from "@gemma/graphics";
    import type {Piece} from "@gemma/graphics/pieces.ts";
    import type {readModel} from "@gemma/scene/model-file.ts";
    type Pieces = Awaited<ReturnType<typeof readModel>>["objects"];
    const places: Points<{position: Vector3; scale: number}> = {
      length: 1, position: Float64Array.of(1, 2, 3), scale: Float64Array.of(1)
    };
    export default class {
      execute(): { pieces: Pieces; light: Light; thing: Thing; view: Scene; drawing: Drawing; path: Path; color: Color; t: Transform<3>;
        mesh: Mesh<{position:Kind<Vector3>}>; places: typeof places; piece: Piece; lines: Lines }[] {return []}
    }`,
  js: `export default class {
      /** @param {{ point: number | null }[]} rows */
      execute(rows) { return rows.map(({ point }) => ({ answer: point })) }
    }`,
  jsMissing: `export default class {
      /** @param {*} rows */
      execute(rows) { return [] }
    }`,
  numbered: `import type {Several} from "@gemma/core";
    export default class { execute(rows: {x0:string|null; x:Several<number|null>}[]) {return []} }`,
  undefined: `export default class { execute(rows: {width:number|null|undefined}[]) {return []} }`,
  badRange: `import type {Range} from "@gemma/core";
    export default class { depth: Range<0,1> = -1 }`,
  nested: `import type {Range} from "@gemma/core";
    export default class { offset: readonly [Range<0,1>, Range<0,1>] = [0, 2] as const }`,
  names: `import type {Names} from "@gemma/core";
    export default class { enabled: boolean & Names<["Off"]> = false }`,
  recursive: `type Branch = { child?: Branch }; export default class { execute(): { branch: Branch }[] {return []} }`,
  shape: `export default class { async *execute() {yield [{count: 1}]; return [{rate: 1}]} }`,
  any: `export default class { execute(rows: { picture: any }[]) { return [] } }`,
};
const path = (key: string) => resolve("reader/examples", key + (key.startsWith("js") ? ".js" : ".ts"));
const api = new API();
let project: Awaited<ReturnType<typeof programFor>>;
beforeAll(async () => {
  const files = Object.fromEntries(Object.entries(examples).map(([key, text]) => [path(key), text]));
  project = await programFor(api, ".", Object.keys(files), files);
}, 30000);
afterAll(() => api.close());
const read = async (key: keyof typeof examples) => readNode(await project.source(path(key)), project.checker);

test("fields keep their written order and controls without constructing an instance", async () => {
  const { args, fields, execute } = await read("fields");
  expect(execute).toBe("none");
  expect(Object.keys(args)).toEqual(["id", "title"]);
  expect(args.id.kind).toEqual({ type: "number", nullable: true });
  expect(args.title.optional).toBe(true);
  expect(Object.keys(fields)).toEqual(["speed","mode","enabled","size","value","gain","duration","file","code"]);
  expect(fields.value.kind).toEqual({ type:"number", min:0, max:1, step:0.1, span:[0,1], unit:"%" });
  expect(fields.gain.kind).toEqual({ type:"number", min:0, unit:"%" });
  expect(fields.duration.kind).toEqual({ type:"number", min:0, max:60, unit:"s" });
  expect(fields.enabled.kind).toEqual({ type:"boolean", names:["Off","On"] });
  expect(fields.size.kind).toMatchObject({ type:"vector", length:2, names:["Width","Height"] });
  expect(fields.file.kind).toEqual({ type:"address", address:".png", save:true });
  expect(fields.code.kind).toEqual({ type:"string", language:"wgsl" });
  expect(fields.mode.kind).toMatchObject({ type: "choice", union:[{literal:"Slow"},{literal:"Medium"},{literal:"Fast"}] });
  expect(fields.speed.kind).toMatchObject({ type: "choice", union:[{literal:"Fast"},{literal:"Medium"},{literal:"Slow"}] });
});
test("inherited methods retain omission and gaps independently", async () => {
  const { inputs, outputs } = await read("clamp");
  expect(inputs.point.optional).toBe(true);
  expect(inputs.value).toMatchObject({ help: "A value to limit.", label: "Amount", field: "value", optional: true, kind: { type:"number", nullable:true } });
  expect(outputs.result.kind).toEqual({ type:"number", nullable:true });
});
test("one constrained parameter occurs at several sites", async () => {
  const { variables, inputs, outputs } = await read("find");
  expect(variables[0].bound?.type).toBe("union");
  expect(inputs.value.field).toBe("value");
  expect(inputs.value.kind).toEqual({type:"variable", id:0, nullable:true});
  expect(inputs.list.kind).toMatchObject({ type:"array", items:outputs.first.kind });
});
test("a mapped input and chained conditional output refer to the same variable", async () => {
  const { inputs, outputs } = await read("generic");
  expect(Object.keys(inputs)).toEqual(["from", "to"]);
  expect(inputs.from.kind).toEqual(outputs.item.kind);
  expect(outputs.inline.kind).toEqual(outputs.value.kind);
  expect(outputs.value.kind).toEqual({
    type: "conditional", id: 0, extends: { type: "string" }, yes: { type: "number" },
    no: { type: "conditional", id: 0, extends: { type: "boolean" }, yes: { type: "boolean" }, no: { type: "variable", id: 0 } },
  });
});
test("input controls apply to the local value without widening it", async () => {
  const { fields, outputs } = await read("annotated");
  expect(Object.keys(fields)).toEqual(["inputs", "outputs", "level", "file"]);
  expect(fields.level.kind).toEqual({type:"number", min:0, max:1, unit:"%"});
  expect(fields.file.kind).toEqual({type:"address", address:".txt"});
  expect(outputs.duration.kind).toEqual({type:"number", unit:"s", nullable:true});
});
test("the awaited result preserves vectors and media", async () => {
  const { inputs, outputs, execute } = await read("load");
  expect(execute).toBe("async");
  expect(inputs.sound.kind.type).toBe("sound");
  expect(outputs.image.kind.type).toBe("texture");
  expect(outputs.size.kind).toMatchObject({ type:"vector", length:2 });
});
test("a generator can accept several sockets", async () => {
  const { inputs, execute } = await read("progress");
  expect(execute).toBe("generator");
  expect(inputs.image).toMatchObject({ kind:{ type:"number", nullable:true }, several:{ min:2 }, optional:true });
});
test("scene attributes keep their names and semantic types", async () => {
  const { outputs } = await read("scene");
  expect(outputs.pieces.kind).toMatchObject({type:"array", items:{type:"struct", fields:{geometry:{type:"mesh"}, placement:{type:"union"}}}});
  expect(outputs.light.kind.name).toBe("light");
  expect(outputs.thing.kind.name).toBe("object");
  expect(outputs.view.kind.name).toBe("scene");
  expect(outputs.view.kind).toMatchObject({ fields: { camera: { fields: { lens: { union: [{literal:"Perspective"},{literal:"Orthographic"}] } } } } });
  expect(outputs.piece.kind.name).toBe("text piece");
  expect(outputs.drawing.kind).toMatchObject({ type:"drawing", fields:{layers:{type:"array",items:{fields:{stroke:{optional:{name:"stroke"}}}}}} });
  expect(outputs.lines.kind).toMatchObject({ fields:{links:{items:{name:"link"}}} });
  expect(outputs.path.kind).toMatchObject({ type:"path", fields:{contours:{type:"array"}} });
  expect(outputs.color.kind).toMatchObject({type:"color",name:"color",length:4});
  expect(outputs.t.kind).toMatchObject({ type:"transform", name:"3D transform" });
  expect(outputs.mesh.kind).toMatchObject({ type:"mesh", mesh:{ position:{type:"vector", length:3} } });
  expect(outputs.places.kind.type).toBe("points");
}, 20000);
test("JavaScript gets its inputs from JSDoc", async () => {
  expect((await read("js")).outputs.answer.kind).toEqual({ type:"number", nullable:true });
});
test("missing JavaScript row types explain how to annotate the method", async () => {
  await expect(read("jsMissing")).rejects.toThrow("JSDoc above execute");
});
for (const [key, member] of Object.entries({numbered:"x0", undefined:"width", badRange:"depth", nested:"offset[1]", names:"enabled", recursive:"branch", shape:"rate", any:"picture"})) {
  test("reject " + key + " where " + member + " is declared", async () => {
    const error = await read(key as keyof typeof examples).catch(e => e);
    expect(error).toBeInstanceOf(NodeError);
    expect(error.file).toBe(path(key));
    expect(error.line).toBeGreaterThan(0);
    expect(error.message).toContain(member);
  });
}
