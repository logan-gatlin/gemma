import type { Table } from "../libraries/core/index.ts";
import type { Canvas } from "../src/types.ts";
import { bare } from "./gpu.ts";

interface Place { readonly name: string; readonly group: number; readonly binding: number }
interface List extends Place { readonly start: number; readonly stride: number }
interface Picture extends Place { readonly sampler: readonly [group: number, binding: number] | null; readonly plain: boolean; readonly arrayed: boolean; readonly depth: boolean }
interface Step {
  readonly text: string; readonly blocks: readonly Place[]; readonly lists: readonly List[]; readonly textures: readonly Picture[];
  readonly writes: readonly (Place & { readonly each: number })[]; readonly images: readonly Place[]; readonly masked: boolean; readonly room: readonly [across: number, down: number];
}
export interface Words { readonly lines: readonly string[]; readonly steps: readonly (Omit<Step, "text"> & { readonly text: readonly number[] })[]; readonly words: Table<number> }
interface Listening { readonly keep?: boolean; lost(wanted: boolean): void; fails(error: unknown): void; less(kind: string, said: string): void }
interface Clipping { readonly LOWER_LEFT_EXT: number; readonly ZERO_TO_ONE_EXT: number; clipControlEXT(origin: number, depth: number): void }
type Area = readonly [left: number, low: number, width: number, height: number];
type Bytes = ArrayBuffer | ArrayBufferView & { readonly BYTES_PER_ELEMENT?: number };
interface Shape { readonly size: readonly number[] | { readonly width: number; readonly height?: number; readonly depthOrArrayLayers?: number }; readonly format: string; readonly mipLevelCount?: number; readonly sampleCount?: number }
interface Look { readonly baseMipLevel?: number; readonly mipLevelCount?: number; readonly baseArrayLayer?: number; readonly swizzle?: string }
interface Sampling { readonly magFilter?: string; readonly minFilter?: string; readonly mipmapFilter?: string; readonly addressModeU?: string; readonly addressModeV?: string; readonly maxAnisotropy?: number; readonly compare?: string }
type Layout = "auto" | readonly { readonly entries: readonly { readonly binding: number; readonly texture?: { readonly multisampled?: boolean; readonly sampleType?: string } }[] }[];
type Groups = readonly ReadonlyMap<number, object>[];
interface Column { readonly arrayStride: number; readonly stepMode?: string; readonly attributes: readonly { readonly shaderLocation: number; readonly offset: number; readonly format: string }[] }
interface Factors { readonly srcFactor: string; readonly dstFactor: string }
interface Settled { readonly depth?: { readonly depthCompare: string; readonly depthWriteEnabled: boolean; readonly depthBias?: number; readonly depthBiasSlopeScale?: number }; readonly blend?: { readonly color: Factors; readonly alpha: Factors } }
interface Staged { readonly module: { readonly mark: string }; readonly entryPoint: string; readonly constants?: Table<number> }
interface Numbers { readonly BYTES_PER_ELEMENT: number; new (room: ArrayBufferLike, start: number, count: number): ArrayBufferView }
interface Copy { low: number; high: number; readonly own: WebGLBuffer | null }

const WIDE = 4096, SPARE = 31, LARGE = 2 ** 24, full = "There is too little free memory on the graphics card.";
const globals = {
  GPUBufferUsage: { MAP_READ: 1, MAP_WRITE: 2, COPY_SRC: 4, COPY_DST: 8, INDEX: 16, VERTEX: 32, UNIFORM: 64, STORAGE: 128, INDIRECT: 256, QUERY_RESOLVE: 512 },
  GPUTextureUsage: { COPY_SRC: 1, COPY_DST: 2, TEXTURE_BINDING: 4, STORAGE_BINDING: 8, RENDER_ATTACHMENT: 16 },
  GPUShaderStage: { VERTEX: 1, FRAGMENT: 2, COMPUTE: 4 },
  GPUMapMode: { READ: 1, WRITE: 2 },
};
const compares = ["never", "less", "equal", "less-equal", "greater", "not-equal", "greater-equal", "always"], compared = (name: string) => 0x200 + compares.indexOf(name);
const isDepth = (format: string) => format.startsWith("depth"), given = <T>(table: Table<T | undefined>, name: string): T => table[name] ?? fail(name);
const fail = (said: string): never => { throw new Error(`WebGL has no ${said}`); };
const nothing: Step = { text: "", blocks: [], lists: [], textures: [], writes: [], images: [], masked: false, room: [1, 1] };
const none = { ...nothing, text: "void main() {}" };
const corner = { ...nothing, text: "void main() { gl_Position = vec4(float(gl_VertexID & 1) * 4.0 - 1.0, float(gl_VertexID >> 1) * 4.0 - 1.0, 0.0, 1.0); }" };
const exact = "precision highp float; precision highp int; precision highp sampler2D; precision highp usampler2D;\n";
const putter = { ...nothing, text: `${exact}flat in uint gemma_put; layout(location = 0) out uvec4 put; void main() { put = uvec4(gemma_put); }` };
const packing = { ...nothing, text: `${exact}uniform usampler2D loose; uniform uint low; layout(location = 0) out uvec4 row;
void main() {
  uvec2 at = uvec2(gl_FragCoord.xy) - uvec2(0u, low);
  uint i = 4u * (at.y * ${WIDE}u + at.x);
  uvec4 made;
  for (uint k = 0u; k < 4u; k++) made[k] = texelFetch(loose, ivec2(int((i + k) % ${WIDE}u), int((i + k) / ${WIDE}u)), 0).x;
  row = made;
}` };
const unpacking = { ...nothing, text: `${exact}uniform usampler2D sheet; uniform uint low; layout(location = 0) out uvec4 one;
void main() {
  uvec2 at = uvec2(gl_FragCoord.xy);
  one = uvec4(texelFetch(sheet, ivec2(int(at.x / 4u + at.y % 4u * ${WIDE / 4}u), int(low + at.y / 4u)), 0)[at.x % 4u]);
}` };
const spreader = (value: string) => ({ ...nothing, text: `${exact}uniform sampler2D narrow; uniform int level; layout(location = 0) out vec4 wide;
void main() { vec4 c = texelFetch(narrow, ivec2(gl_FragCoord.xy), level); wide = ${value}; }` });

function marked(code: string) {
  let mark = 0x811c9dc5;
  for (let i = 0; i < code.length; i++) mark = Math.imul(mark ^ code.charCodeAt(i), 0x01000193) >>> 0;
  return `${mark.toString(16)}-${code.length}`;
}

function layered(text: string, name: string) {
  let out = text.replace(`uniform highp sampler2D ${name};`, `uniform highp sampler2DArray ${name};\nuniform int ${name}_layer;`);
  const head = `texelFetch(${name}, `;
  for (let at = 0; (at = out.indexOf(head, at)) >= 0; at += head.length) {
    let deep = 0, end = at + head.length;
    for (; deep || out[end] !== ","; end++) deep += out[end] === "(" ? 1 : out[end] === ")" ? -1 : 0;
    out = `${out.slice(0, at + head.length)}ivec3(${out.slice(at + head.length, end)}, ${name}_layer)${out.slice(end)}`;
  }
  return out;
}

function deviceOf(gl: WebGL2RenderingContext, library: Words, { fails, less }: Pick<Listening, "fails" | "less">) {
  if (!gl.getExtension("EXT_color_buffer_float") && !gl.isContextLost()) fail("float pictures");
  const smooth = gl.getExtension("OES_texture_float_linear"), soon = gl.getExtension("KHR_parallel_shader_compile"), clip = gl.getExtension("EXT_clip_control") as Clipping | null, slanted = gl.getExtension("EXT_texture_filter_anisotropic");
  const bgra = "bgra8unorm-srgb";
  function swap(data: Uint8Array, row: number, width: number, height: number) {
    for (let y = 0; y < height; y++) for (let i = y * row, end = i + 4 * width; i < end; i += 4) {
      const red = data[i];
      data[i] = data[i + 2];
      data[i + 2] = red;
    }
  }
  const formats: Table<readonly [inner: number, layout: number, type: number, many: number]> = {
    rgba8unorm: [gl.RGBA8, gl.RGBA, gl.UNSIGNED_BYTE, 4],
    [bgra]: [gl.SRGB8_ALPHA8, gl.RGBA, gl.UNSIGNED_BYTE, 4],
    "rgba8unorm-srgb": [gl.SRGB8_ALPHA8, gl.RGBA, gl.UNSIGNED_BYTE, 4],
    r8unorm: [gl.R8, gl.RED, gl.UNSIGNED_BYTE, 1],
    r16float: [gl.R16F, gl.RED, gl.HALF_FLOAT, 1],
    r32float: [gl.R32F, gl.RED, gl.FLOAT, 1],
    rg32float: [gl.RG32F, gl.RG, gl.FLOAT, 2],
    rgba16float: [gl.RGBA16F, gl.RGBA, gl.HALF_FLOAT, 4],
    rgba32float: [gl.RGBA32F, gl.RGBA, gl.FLOAT, 4],
    depth32float: [gl.DEPTH_COMPONENT32F, gl.DEPTH_COMPONENT, gl.FLOAT, 1],
    rows: [gl.RGBA32UI, gl.RGBA_INTEGER, gl.UNSIGNED_INT, 4],
    loose: [gl.R32UI, gl.RED_INTEGER, gl.UNSIGNED_INT, 1],
  };
  const lists: Table<Numbers> = { [gl.UNSIGNED_BYTE]: Uint8Array, [gl.FLOAT]: Float32Array, [gl.HALF_FLOAT]: Uint16Array, [gl.UNSIGNED_INT]: Uint32Array };
  const wide = smooth ? "rgba32float" : "rgba16float", twins: Table<string | undefined> = { r8unorm: "rgba8unorm", r32float: wide, ...!smooth && { rg32float: wide } };
  const factors = { zero: gl.ZERO, one: gl.ONE, "one-minus-src": gl.ONE_MINUS_SRC_COLOR, "src-alpha": gl.SRC_ALPHA, "one-minus-src-alpha": gl.ONE_MINUS_SRC_ALPHA };
  const filters = { nearest: gl.NEAREST, linear: gl.LINEAR, "nearest nearest": gl.NEAREST_MIPMAP_NEAREST, "nearest linear": gl.NEAREST_MIPMAP_LINEAR, "linear nearest": gl.LINEAR_MIPMAP_NEAREST, "linear linear": gl.LINEAR_MIPMAP_LINEAR };
  const edges = { "clamp-to-edge": gl.CLAMP_TO_EDGE, repeat: gl.REPEAT, "mirror-repeat": gl.MIRRORED_REPEAT };
  const columns: Table<readonly [size: number, type: number]> = { float32: [1, gl.FLOAT], float32x2: [2, gl.FLOAT], float32x3: [3, gl.FLOAT], float32x4: [4, gl.FLOAT], uint32: [1, gl.UNSIGNED_INT] };
  const most = Math.min(...["rgba8unorm", "rgba8unorm-srgb", "rgba16float", "depth32float"].map(format => gl.getInternalformatParameter(gl.RENDERBUFFER, formats[format][0], gl.SAMPLES)[0] ?? 0));
  const top = `#version 300 es\n#define GEMMA_Z(p) ${clip ? "(p).z" : "(2.0 * (p).z - (p).w)"}\n`;
  const frames = new Map<string, WebGLFramebuffer>(), samplers = new Map<string, WebGLSampler>(), scopes: string[] = [], direct = new Map<string, boolean>(), bound: (Texture | undefined)[] = [], spreads: WebGLProgram[] = [], shown = new Set<{ readonly texture?: Texture }>();
  let serial = 0, unit = -1, aimed: WebGLFramebuffer | null = null, room: Area = [0, 0, 1, 1], boxed = false, running: WebGLProgram | undefined, reach = 0, packs: Table<{ readonly program: WebGLProgram; readonly low: WebGLUniformLocation | null }> | undefined, lack = false;

  if (clip) clip.clipControlEXT(clip.LOWER_LEFT_EXT, clip.ZERO_TO_ONE_EXT);
  gl.frontFace(gl.CW);
  gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);
  gl.pixelStorei(gl.PACK_ALIGNMENT, 1);

  interface Goal { readonly texture: Texture; readonly level: number; readonly layer: number }
  interface View extends Goal { readonly levels: number; readonly swizzle?: string }
  interface Slice { readonly buffer: Buffer; readonly offset?: number; readonly size?: number }
  interface Spot { readonly texture: Texture; readonly mipLevel?: number; readonly origin?: readonly number[] }
  type Program = Awaited<ReturnType<typeof made>>;
  interface Drawing extends Settled { readonly made: Program; readonly buffers: readonly Column[] }
  interface Working { readonly step: Step; readonly made: readonly Program[] }
  type Work = (() => void)[];

  function frameOf(colors: readonly Goal[], depth?: Goal) {
    const all = depth ? [...colors, depth] : colors, key = `${colors.length}:${all.map(({ texture, level, layer }) => `${texture.id}.${level}.${layer}`)}`;
    const known = frames.get(key);
    if (known) return known;
    const frame = gl.createFramebuffer(), points = colors.map((_, i) => gl.COLOR_ATTACHMENT0 + i);
    gl.bindFramebuffer(gl.DRAW_FRAMEBUFFER, frame);
    all.forEach(({ texture, level, layer }, i) => {
      const { own, target, many, arrayed } = texture, point = points[i] ?? gl.DEPTH_ATTACHMENT;
      if (many > 1) gl.framebufferRenderbuffer(gl.DRAW_FRAMEBUFFER, point, gl.RENDERBUFFER, own);
      else if (arrayed) gl.framebufferTextureLayer(gl.DRAW_FRAMEBUFFER, point, own, level, layer);
      else gl.framebufferTexture2D(gl.DRAW_FRAMEBUFFER, point, target, own, level);
      texture.frames.add(key);
    });
    gl.drawBuffers(points.length ? points : [gl.NONE]);
    gl.bindFramebuffer(gl.DRAW_FRAMEBUFFER, aimed);
    frames.set(key, frame);
    return frame;
  }
  function aim(frame: WebGLFramebuffer | null, area = room) {
    gl.bindFramebuffer(gl.DRAW_FRAMEBUFFER, aimed = frame);
    gl.viewport(...room = area);
  }
  function box(on: boolean) {
    if (on !== boxed) gl[on ? "enable" : "disable"](gl.SCISSOR_TEST);
    boxed = on;
  }
  function use(program: WebGLProgram) {
    if (running !== program) gl.useProgram(running = program);
  }
  function pick(next: number) {
    if (unit !== next) gl.activeTexture(gl.TEXTURE0 + (unit = next));
  }
  function bind(at: number, texture: Texture, first = 0, count = texture.mipLevelCount) {
    const { target, own } = texture;
    if (bound[at] !== texture) {
      pick(at);
      gl.bindTexture(target, own);
      bound[at] = texture;
    }
    if (texture.first === first && texture.count === count) return;
    pick(at);
    gl.texParameteri(target, gl.TEXTURE_BASE_LEVEL, first);
    gl.texParameteri(target, gl.TEXTURE_MAX_LEVEL, first + count - 1);
    Object.assign(texture, { first, count });
  }
  function claim(bytes: number) {
    if (bytes >= LARGE) for (let said = gl.getError(); said; said = gl.getError()) lack ||= said === gl.OUT_OF_MEMORY;
  }
  function rest() {
    box(false);
    gl.disable(gl.DEPTH_TEST);
    gl.disable(gl.BLEND);
    while (reach) gl.disableVertexAttribArray(--reach);
  }
  function blit(from: Goal, to: Goal, width: number, height: number, depth: boolean) {
    const source = depth ? frameOf([], from) : frameOf([from]), goal = depth ? frameOf([], to) : frameOf([to]), was = boxed;
    gl.bindFramebuffer(gl.READ_FRAMEBUFFER, source);
    gl.bindFramebuffer(gl.DRAW_FRAMEBUFFER, goal);
    box(false);
    gl.blitFramebuffer(0, 0, width, height, 0, 0, width, height, depth ? gl.DEPTH_BUFFER_BIT : gl.COLOR_BUFFER_BIT, gl.NEAREST);
    box(was);
    gl.bindFramebuffer(gl.DRAW_FRAMEBUFFER, aimed);
  }

  class Texture {
    readonly id = ++serial;
    readonly frames = new Set<string>();
    readonly width: number;
    readonly height: number;
    readonly layers: number;
    readonly format: string;
    readonly mipLevelCount: number;
    readonly many: number;
    readonly arrayed: boolean;
    readonly target: number;
    readonly own: WebGLTexture;
    version = 0;
    first?: number;
    count?: number;
    from?: number;
    even?: Texture;
    wide?: Texture;
    blank?: Texture;
    constructor({ size, format, mipLevelCount = 1, sampleCount = 1 }: Shape, arrayed?: boolean) {
      const [width, height = 1, layers = 1] = "width" in size ? [size.width, size.height, size.depthOrArrayLayers] : size, [inner, , type, parts] = given(formats, format), many = sampleCount > 1 ? Math.min(sampleCount, most) : 1, bytes = width * height * layers * many * parts * lists[type].BYTES_PER_ELEMENT;
      if (many < sampleCount) less("edges", `This graphics card smooths edges with ${many} samples for each pixel, not with ${sampleCount}`);
      this.width = width;
      this.height = height;
      this.layers = layers;
      this.format = format;
      this.mipLevelCount = mipLevelCount;
      this.many = many;
      this.arrayed = arrayed ?? (isDepth(format) && many === 1 || layers > 1);
      this.target = many > 1 ? gl.RENDERBUFFER : this.arrayed ? gl.TEXTURE_2D_ARRAY : gl.TEXTURE_2D;
      this.own = many > 1 ? gl.createRenderbuffer() : gl.createTexture();
      if (many > 1) {
        gl.bindRenderbuffer(gl.RENDERBUFFER, this.own);
        gl.renderbufferStorageMultisample(gl.RENDERBUFFER, many, inner, width, height);
        claim(bytes);
        return;
      }
      bind(SPARE, this);
      if (this.arrayed) gl.texStorage3D(this.target, mipLevelCount, inner, width, height, layers);
      else gl.texStorage2D(this.target, mipLevelCount, inner, width, height);
      claim(bytes);
      if (!isDepth(format)) return;
      const was = boxed;
      box(false);
      gl.depthMask(true);
      for (let level = 0; level < mipLevelCount; level++) for (let layer = 0; layer < layers; layer++) {
        gl.bindFramebuffer(gl.DRAW_FRAMEBUFFER, frameOf([], { texture: this, level, layer }));
        gl.clearBufferfv(gl.DEPTH, 0, [0]);
      }
      gl.bindFramebuffer(gl.DRAW_FRAMEBUFFER, aimed);
      box(was);
    }
    get depthOrArrayLayers() { return this.layers; }
    get flat(): Texture {
      if (this.many === 1) return this;
      return this.renewed("even", { format: this.format }, false, twin => blit(this.createView(), twin.createView(), this.width, this.height, isDepth(this.format)));
    }
    createView({ baseMipLevel: level = 0, mipLevelCount: levels = this.mipLevelCount - level, baseArrayLayer: layer = 0, swizzle }: Look = {}): View {
      return { texture: this, swizzle, level, levels, layer };
    }
    renewed(name: "even" | "wide", spec: Omit<Shape, "size">, arrayed: boolean, fill: (twin: Texture) => void) {
      const { width, height, layers } = this, twin = this[name] ??= new Texture({ size: [width, height, layers], ...spec }, arrayed);
      if (twin.from !== this.version) fill(twin);
      twin.from = this.version;
      return twin;
    }
    shown(swizzle?: string) {
      const format = swizzle && twins[this.format];
      if (!format) return this.flat;
      return this.renewed("wide", { format, mipLevelCount: this.mipLevelCount }, this.arrayed, twin => {
        const was = [aimed, room] as const, inside = boxed, pair = this.format.startsWith("rg"), program = spreads[Number(pair)] ??= joined(corner, spreader(pair ? "vec4(c.rg, 0.0, 1.0)" : "vec4(c.rrr, 1.0)"));
        use(program);
        rest();
        bind(SPARE, this);
        gl.bindSampler(SPARE, plainly);
        gl.uniform1i(gl.getUniformLocation(program, "narrow"), SPARE);
        for (let level = 0; level < this.mipLevelCount; level++) {
          aim(frameOf([twin.createView({ baseMipLevel: level })]), [0, 0, Math.max(1, this.width >> level), Math.max(1, this.height >> level)]);
          gl.uniform1i(gl.getUniformLocation(program, "level"), level);
          gl.drawArrays(gl.TRIANGLES, 0, 3);
        }
        aim(...was);
        box(inside);
      });
    }
    write(level: number, [x, y, z = 0]: readonly number[], [width, height]: readonly number[], bytes: Uint8Array, row: number) {
      const [, layout, type, many] = formats[this.format], List = lists[type], step = List.BYTES_PER_ELEMENT, count = ((height - 1) * row) / step + width * many;
      if (this.format === bgra) {
        bytes = new Uint8Array(bytes.subarray(0, count));
        swap(bytes, row, width, height);
      }
      const list = bytes.byteOffset % step ? new List(bytes.slice().buffer, 0, count) : new List(bytes.buffer, bytes.byteOffset, count);
      this.version++;
      bind(SPARE, this, this.first, this.count);
      pick(SPARE);
      gl.pixelStorei(gl.UNPACK_ROW_LENGTH, row / step / many);
      if (this.arrayed) gl.texSubImage3D(this.target, level, x, y, z, width, height, 1, layout, type, list);
      else gl.texSubImage2D(this.target, level, x, y, width, height, layout, type, list);
      gl.pixelStorei(gl.UNPACK_ROW_LENGTH, 0);
    }
    destroy() {
      for (const key of this.frames) {
        gl.deleteFramebuffer(frames.get(key) ?? null);
        frames.delete(key);
      }
      bound.forEach((texture, at) => { if (texture === this) bound[at] = undefined; });
      if (this.many > 1) gl.deleteRenderbuffer(this.own); else gl.deleteTexture(this.own);
      this.even?.destroy();
      this.wide?.destroy();
      this.blank?.destroy();
    }
  }
  const blankOf = (texture: Texture) => (texture.blank ??= new Texture({ size: [texture.width, texture.height], format: "rgba8unorm", sampleCount: texture.many })).createView();
  function reading(texture: Texture, level = 0) {
    gl.bindFramebuffer(gl.READ_FRAMEBUFFER, frameOf([{ texture, level, layer: 0 }]));
  }

  const targets = { uniform: gl.UNIFORM_BUFFER, vertex: gl.ARRAY_BUFFER, index: gl.ELEMENT_ARRAY_BUFFER };
  class Buffer {
    readonly copies = new Map<string, Copy>();
    readonly size: number;
    held?: Uint8Array<ArrayBuffer>;
    drawn = false;
    drawing?: Texture;
    cast?: WebGLBuffer;
    told?: Uint32Array;
    pack?: WebGLBuffer;
    packed = 0;
    kept?: { readonly size: number; readonly turn?: (bytes: ArrayBuffer) => void };
    constructor({ size }: { readonly size: number }) { this.size = size; }
    get bytes() { return this.held ??= new Uint8Array(16 * Math.ceil(this.size / 16)); }
    put(offset: number, data: Uint8Array) {
      this.bytes.set(data, offset);
      this.drawn = false;
      for (const copy of this.copies.values()) {
        copy.low = Math.min(copy.low, offset);
        copy.high = Math.max(copy.high, offset + data.length);
      }
    }
    copy(kind: string, make: () => WebGLBuffer | null, fill: (copy: Copy) => void) {
      let copy = this.copies.get(kind);
      if (!copy) this.copies.set(kind, copy = { low: 0, high: this.bytes.length, own: make() });
      if (copy.high > copy.low) fill(copy);
      copy.low = Infinity;
      copy.high = 0;
      return copy.own;
    }
    as(kind: keyof typeof targets) {
      if (this.drawn) return kind === "vertex" ? this.column : fail(`${kind} list from the card`);
      const target = targets[kind];
      return this.copy(kind, () => {
        const own = gl.createBuffer();
        gl.bindBuffer(target, own);
        gl.bufferData(target, this.bytes.length, gl.DYNAMIC_DRAW);
        claim(this.bytes.length);
        return own;
      }, ({ own, low, high }) => {
        gl.bindBuffer(target, own);
        gl.bufferSubData(target, low, this.bytes, low, high - low);
      });
    }
    get sheet() {
      const cells = Math.ceil(this.size / 16);
      return this.drawing ??= new Texture({ size: [Math.min(WIDE, cells), Math.ceil(cells / WIDE)], format: "rows" });
    }
    get rows() {
      if (this.drawn) return this.sheet;
      const own = this.sheet;
      this.copy("rows", () => null, ({ low, high }) => {
        const row = 16 * own.width, from = Math.floor(low / row), to = Math.ceil(high / row), one = to === from + 1;
        const left = one ? Math.floor((low - from * row) / 16) : 0, right = one ? Math.ceil((high - from * row) / 16) : own.width;
        own.write(0, [left, from], [right - left, to - from], this.bytes.subarray(from * row + 16 * left, (to - 1) * row + 16 * right), row);
      });
      return own;
    }
    get column() {
      if (this.cast) return this.cast;
      const { width, height } = this.sheet, own = this.cast = gl.createBuffer();
      gl.bindBuffer(gl.PIXEL_PACK_BUFFER, own);
      gl.bufferData(gl.PIXEL_PACK_BUFFER, 16 * width * height, gl.STREAM_COPY);
      claim(16 * width * height);
      reading(this.sheet);
      gl.readPixels(0, 0, width, height, gl.RGBA_INTEGER, gl.UNSIGNED_INT, 0);
      gl.bindBuffer(gl.PIXEL_PACK_BUFFER, null);
      return own;
    }
    get counts() {
      if (!this.drawn) return new Uint32Array(this.bytes.buffer, 0, 2);
      if (this.told) return this.told;
      const four = new Uint32Array(4);
      reading(this.sheet);
      gl.readPixels(0, 0, 1, 1, gl.RGBA_INTEGER, gl.UNSIGNED_INT, four);
      return this.told = four.subarray(0, 2);
    }
    redrawn() {
      this.drawn = true;
      const rows = this.copies.get("rows");
      if (rows) Object.assign(rows, { low: Infinity, high: 0 });
      gl.deleteBuffer(this.cast ?? null);
      this.cast = this.told = undefined;
    }
    keep(size: number, read: () => void, turn?: (bytes: ArrayBuffer) => void) {
      this.pack ??= gl.createBuffer();
      gl.bindBuffer(gl.PIXEL_PACK_BUFFER, this.pack);
      if (this.packed < size) gl.bufferData(gl.PIXEL_PACK_BUFFER, this.packed = size, gl.STREAM_READ);
      read();
      gl.bindBuffer(gl.PIXEL_PACK_BUFFER, null);
      this.kept = { size, turn };
    }
    async mapAsync() {
      await passed();
      if (!this.kept) return;
      const { size, turn } = this.kept, to = turn ? new Uint8Array(size) : this.bytes;
      gl.bindBuffer(gl.PIXEL_PACK_BUFFER, this.pack ?? null);
      gl.getBufferSubData(gl.PIXEL_PACK_BUFFER, 0, to, 0, size);
      gl.bindBuffer(gl.PIXEL_PACK_BUFFER, null);
      turn?.(to.buffer);
      this.kept = undefined;
    }
    getMappedRange(offset = 0, size = this.size - offset) { return this.bytes.slice(offset, offset + size).buffer; }
    unmap() {}
    destroy() {
      for (const own of [this.pack, this.cast, ...this.copies.values().map(copy => copy.own)]) gl.deleteBuffer(own ?? null);
      this.drawing?.destroy();
      this.copies.clear();
    }
  }

  function passed() {
    const sync = gl.fenceSync(gl.SYNC_GPU_COMMANDS_COMPLETE, 0);
    gl.flush();
    return new Promise<void>(done => {
      const look = () => {
        if (sync && !gl.isContextLost() && gl.clientWaitSync(sync, 0, 0) === gl.TIMEOUT_EXPIRED) return setTimeout(look, 1);
        gl.deleteSync(sync);
        done();
      };
      look();
    });
  }

  function sampler({ magFilter = "nearest", minFilter = "nearest", mipmapFilter = "nearest", addressModeU = "clamp-to-edge", addressModeV = "clamp-to-edge", maxAnisotropy = 1, compare }: Sampling = {}) {
    const key = [magFilter, minFilter, mipmapFilter, addressModeU, addressModeV, maxAnisotropy, compare].join();
    const known = samplers.get(key);
    if (known) return known;
    const own = gl.createSampler(), set = (name: number, value: number) => gl.samplerParameteri(own, name, value);
    set(gl.TEXTURE_MAG_FILTER, given(filters, magFilter));
    set(gl.TEXTURE_MIN_FILTER, given(filters, `${minFilter} ${mipmapFilter}`));
    set(gl.TEXTURE_WRAP_S, given(edges, addressModeU));
    set(gl.TEXTURE_WRAP_T, given(edges, addressModeV));
    if (slanted && maxAnisotropy > 1) set(slanted.TEXTURE_MAX_ANISOTROPY_EXT, Math.min(maxAnisotropy, gl.getParameter(slanted.MAX_TEXTURE_MAX_ANISOTROPY_EXT)));
    if (compare) {
      set(gl.TEXTURE_COMPARE_MODE, gl.COMPARE_REF_TO_TEXTURE);
      set(gl.TEXTURE_COMPARE_FUNC, compared(compare));
    }
    samplers.set(key, own);
    return own;
  }
  const plainly = sampler(), comparing = sampler({ compare: "less" });

  function begun(...texts: string[]) {
    const program = gl.createProgram();
    texts.forEach((text, i) => {
      const shader = gl.createShader(i ? gl.FRAGMENT_SHADER : gl.VERTEX_SHADER);
      if (!shader) return;
      gl.shaderSource(shader, top + text);
      gl.compileShader(shader);
      gl.attachShader(program, shader);
      gl.deleteShader(shader);
    });
    gl.linkProgram(program);
    return program;
  }
  function ended(program: WebGLProgram) {
    if (gl.getProgramParameter(program, gl.LINK_STATUS) || gl.isContextLost()) return program;
    const said = [gl.getProgramInfoLog(program), ...(gl.getAttachedShaders(program) ?? []).map(shader => gl.getShaderInfoLog(shader))].filter(Boolean).join("\n");
    throw Object.assign(new Error(said), { name: "GPUPipelineError" });
  }
  const joined = (...steps: Step[]) => ended(begun(...steps.map(({ text }) => text)));
  function packer() {
    if (packs) return packs;
    const [into, back] = [packing, unpacking].map(step => {
      const program = joined(corner, step);
      return { program, low: gl.getUniformLocation(program, "low") };
    });
    return packs = { into, back };
  }

  async function made(vertex: Step, fragment: Step, layout: Layout, head = "") {
    const steps = [vertex, fragment], sheets = new Set<string>();
    const texts = steps.map((step, i) => step.textures.reduce((text, { name, group, binding, plain, arrayed }) => {
      const spec = layout !== "auto" && layout[group].entries.find(entry => entry.binding === binding)?.texture;
      if (!plain || arrayed || !spec || spec.multisampled || spec.sampleType !== "depth") return text;
      sheets.add(name);
      return layered(text, name);
    }, (i ? head : `invariant gl_Position;\n${head}`) + step.text));
    const program = begun(...texts), place = (name: string) => gl.getUniformLocation(program, name);
    while (soon && !gl.isContextLost() && !gl.getProgramParameter(program, soon.COMPLETION_STATUS_KHR)) await new Promise<void>(done => setTimeout(done, 2));
    use(ended(program));
    let next = 1;
    const units = <P extends Place, M extends object>(parts: readonly P[], more: (name: string) => M) => parts.flatMap((part): (P & M & { readonly unit: number })[] => {
      const where = place(part.name);
      if (!where) return [];
      gl.uniform1i(where, next);
      return [{ ...part, unit: next++, ...more(part.name) }];
    });
    const blocks = steps.flatMap(step => step.blocks).flatMap((block, at) => {
      const index = gl.getUniformBlockIndex(program, block.name);
      if (index === gl.INVALID_INDEX) return [];
      gl.uniformBlockBinding(program, index, at);
      return [{ ...block, at, size: gl.getActiveUniformBlockParameter(program, index, gl.UNIFORM_BLOCK_DATA_SIZE) }];
    });
    const rows = units(steps.flatMap(step => step.lists), name => ({ many: place(`${name}_many`), last: -1 }));
    const textures = units(steps.flatMap(step => step.textures), name => ({ layer: sheets.has(name) ? place(`${name}_layer`) : null }));
    return { program, blocks, rows, textures, masked: fragment.masked, whole: place("gemma_whole"), room: place("gemma_room"), each: place("gemma_each"), skip: place("gemma_skip") };
  }
  const held = <T extends object>(groups: Groups, { group, binding }: Pick<Place, "group" | "binding">) => groups[group].get(binding) as T;
  function ready({ program, blocks, rows, textures }: Program, groups: Groups) {
    for (const part of textures) {
      const { texture, swizzle } = held<View>(groups, part);
      texture.shown(swizzle);
    }
    use(program);
    for (const block of blocks) {
      const { buffer, offset = 0 } = held<Slice>(groups, block);
      gl.bindBufferRange(gl.UNIFORM_BUFFER, block.at, buffer.as("uniform"), offset, Math.min(block.size, buffer.size - offset));
    }
    for (const list of rows) {
      const { buffer, size = buffer.size } = held<Slice>(groups, list), many = Math.floor((size - list.start) / list.stride);
      if (many !== list.last) gl.uniform1ui(list.many, list.last = many);
      bind(list.unit, buffer.rows);
      gl.bindSampler(list.unit, plainly);
    }
    for (const part of textures) {
      const { texture, level, levels, layer, swizzle } = held<View>(groups, part), { sampler: by, plain, depth } = part;
      bind(part.unit, texture.shown(swizzle), level, levels);
      if (part.layer) gl.uniform1i(part.layer, layer);
      gl.bindSampler(part.unit, plain || !by && !depth ? plainly : by ? held<WebGLSampler>(groups, { group: by[0], binding: by[1] }) : comparing);
    }
  }

  function feed(list: readonly Column[], buffers: readonly { readonly buffer: Buffer; readonly offset: number }[]) {
    let count = 0;
    list.forEach(({ arrayStride, stepMode, attributes }, slot) => {
      const { buffer, offset } = buffers[slot];
      if (arrayStride) gl.bindBuffer(gl.ARRAY_BUFFER, buffer.as("vertex"));
      for (const { shaderLocation: at, offset: more, format } of attributes) {
        const [size, type] = given(columns, format), whole = type === gl.UNSIGNED_INT;
        count = Math.max(count, at + 1);
        if (!arrayStride) {
          gl.disableVertexAttribArray(at);
          if (whole) gl.vertexAttribI4ui(at, new Uint32Array(buffer.bytes.buffer, offset + more, 1)[0], 0, 0, 1);
          else gl.vertexAttrib4fv(at, [...new Float32Array(buffer.bytes.buffer, offset + more, size), ...[0, 0, 0, 1].slice(size)]);
          continue;
        }
        gl.enableVertexAttribArray(at);
        if (whole) gl.vertexAttribIPointer(at, size, type, arrayStride, offset + more);
        else gl.vertexAttribPointer(at, size, type, false, arrayStride, offset + more);
        gl.vertexAttribDivisor(at, Number(stepMode === "instance"));
      }
    });
    for (let at = count; at < reach; at++) gl.disableVertexAttribArray(at);
    reach = count;
  }
  function settle({ depth, blend }: Settled) {
    gl[depth ? "enable" : "disable"](gl.DEPTH_TEST);
    gl[blend ? "enable" : "disable"](gl.BLEND);
    gl[depth?.depthBias ? "enable" : "disable"](gl.POLYGON_OFFSET_FILL);
    if (depth) {
      gl.depthFunc(compared(depth.depthCompare));
      gl.depthMask(depth.depthWriteEnabled);
      gl.polygonOffset(depth.depthBiasSlopeScale ?? 0, depth.depthBias ?? 0);
    }
    if (blend) gl.blendFuncSeparate(given(factors, blend.color.srcFactor), given(factors, blend.color.dstFactor), given(factors, blend.alpha.srcFactor), given(factors, blend.alpha.dstFactor));
  }

  class Pass<P> {
    readonly groups: Groups[number][] = [];
    readonly work: Work;
    pipe?: P;
    constructor(work: Work) { this.work = work; }
    setPipeline(pipe: P) { this.pipe = pipe; }
    setBindGroup(at: number, group: Groups[number]) { this.groups[at] = group; }
  }
  interface Rendering {
    readonly colorAttachments: readonly { readonly view: View; readonly loadOp: string; readonly clearValue?: readonly number[] }[];
    readonly depthStencilAttachment?: { readonly view: View; readonly depthLoadOp?: string; readonly depthClearValue?: number };
  }
  class RenderPass extends Pass<Drawing> {
    readonly buffers: { readonly buffer: Buffer; readonly offset: number }[] = [];
    readonly colors: readonly View[];
    readonly depth?: View;
    index?: Buffer;
    constructor(work: Work, { colorAttachments, depthStencilAttachment: depth }: Rendering) {
      super(work);
      this.colors = colorAttachments.map(({ view }) => view);
      this.depth = depth?.view;
      const { colors } = this, { texture: { width, height }, level } = colors[0] ?? depth?.view ?? fail("empty pass");
      work.push(() => {
        aim(frameOf(colors, depth?.view), [0, 0, Math.max(1, width >> level), Math.max(1, height >> level)]);
        box(false);
        for (const { texture } of depth ? [...colors, depth.view] : colors) texture.version++;
        colorAttachments.forEach(({ loadOp, clearValue = [0, 0, 0, 0] }, i) => { if (loadOp === "clear") gl.clearBufferfv(gl.COLOR, i, [...clearValue]); });
        if (depth?.depthLoadOp !== "clear") return;
        gl.depthMask(true);
        gl.clearBufferfv(gl.DEPTH, 0, [depth.depthClearValue ?? 0]);
      });
    }
    setVertexBuffer(slot: number, buffer: Buffer, offset = 0) { this.buffers[slot] = { buffer, offset }; }
    setIndexBuffer(buffer: Buffer) { this.index = buffer; }
    setViewport(left: number, low: number, width: number, height: number, near: number, far: number) {
      this.work.push(() => {
        gl.viewport(...room = [left, low, width, height]);
        gl.depthRange(near, far);
      });
    }
    setScissorRect(...area: Area) {
      this.work.push(() => {
        box(true);
        gl.scissor(...area);
      });
    }
    #draw(draw: () => void, index?: Buffer) {
      const { pipe = fail("pipeline"), colors, depth } = this, groups = [...this.groups], buffers = [...this.buffers];
      this.work.push(() => {
        ready(pipe.made, groups);
        feed(pipe.buffers, buffers);
        settle(pipe);
        if (index) gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, index.as("index"));
        const { masked, whole } = pipe.made;
        if (!masked) return draw();
        if (!colors.length && depth) aim(frameOf([blankOf(depth.texture)], depth));
        gl.colorMask(false, false, false, false);
        gl.enable(gl.SAMPLE_ALPHA_TO_COVERAGE);
        gl.uniform1f(whole, 0);
        draw();
        gl.disable(gl.SAMPLE_ALPHA_TO_COVERAGE);
        gl.colorMask(true, true, true, true);
        if (!colors.length) return aim(frameOf([], depth));
        gl.depthFunc(gl.EQUAL);
        gl.depthMask(false);
        gl.uniform1f(whole, 1);
        draw();
      });
    }
    draw(count: number, times = 1) { this.#draw(() => gl.drawArraysInstanced(gl.TRIANGLES, 0, count, times)); }
    drawIndexed(count: number, times = 1) { this.#draw(() => gl.drawElementsInstanced(gl.TRIANGLES, count, gl.UNSIGNED_INT, 0, times), this.index); }
    drawIndirect(buffer: Buffer) {
      this.#draw(() => {
        const [count, times] = buffer.counts;
        gl.drawArraysInstanced(gl.TRIANGLES, 0, count, times);
      });
    }
    end() { this.work.push(() => gl.depthRange(0, 1)); }
  }
  class ComputePass extends Pass<Working> {
    dispatchWorkgroups(across: number, down = 1) {
      const { step, made } = this.pipe ?? fail("pipeline"), groups = [...this.groups], [wide, high] = step.room;
      this.work.push(() => {
        rest();
        if (step.images.length) {
          const goals = step.images.map(image => held<View>(groups, image)), [{ texture: { width, height } }] = goals;
          aim(frameOf(goals), [0, 0, Math.min(width, across * wide), Math.min(height, down * high)]);
          for (const { texture } of goals) texture.version++;
          ready(made[0], groups);
          gl.uniform2i(made[0].room, width, height);
          return gl.drawArrays(gl.TRIANGLES, 0, 3);
        }
        step.writes.forEach((list, i) => {
          const { buffer, size = buffer.size } = held<Slice>(groups, list), { sheet } = buffer, rows = Math.ceil(size / 4 / WIDE), loose = new Texture({ size: [WIDE, Math.min(WIDE, rows)], format: "loose" }), { into, back } = packer();
          const turn = ({ program, low }: typeof into, from: Texture, at: number) => {
            use(program);
            gl.uniform1ui(low, at);
            bind(0, from);
            gl.bindSampler(0, plainly);
            gl.drawArrays(gl.TRIANGLES, 0, 3);
          };
          for (let skip = 0; skip < rows; skip += WIDE) {
            const height = Math.min(WIDE, rows - skip), low = skip / 4;
            aim(frameOf([loose.createView()]), [0, 0, WIDE, height]);
            if (buffer.drawn) turn(back, sheet, low);
            else gl.clearBufferuiv(gl.COLOR, 0, [0, 0, 0, 0]);
            ready(made[i], groups);
            gl.uniform2i(made[i].room, WIDE, height);
            gl.uniform1i(made[i].skip, skip);
            gl.uniform1ui(made[i].each, list.each);
            gl.drawArrays(gl.POINTS, 0, across * wide * list.each);
            aim(frameOf([sheet.createView()]), [0, low, sheet.width, Math.min(sheet.height - low, WIDE / 4)]);
            turn(into, loose, low);
          }
          buffer.redrawn();
          loose.destroy();
        });
      });
    }
    end() {}
  }

  const viewOf = ({ texture, mipLevel = 0, origin: [, , layer = 0] = [] }: Spot) => texture.createView({ baseMipLevel: mipLevel, baseArrayLayer: layer });
  class Encoder {
    readonly work: Work = [];
    beginRenderPass(spec: Rendering) { return new RenderPass(this.work, spec); }
    beginComputePass() { return new ComputePass(this.work); }
    copyTextureToTexture(from: Spot, to: Spot, [width, height]: readonly number[]) {
      this.work.push(() => {
        to.texture.version++;
        blit(viewOf({ ...from, texture: from.texture.flat }), viewOf(to), width, height, isDepth(to.texture.format));
      });
    }
    copyTextureToBuffer({ texture, mipLevel: level, origin: [x = 0, y = 0] = [] }: Spot, { buffer, offset = 0, bytesPerRow }: Slice & { readonly bytesPerRow: number }, [width, height]: readonly number[]) {
      this.work.push(() => {
        const { format } = texture, [, layout, type, many] = given(formats, format), List = lists[type], row = bytesPerRow / List.BYTES_PER_ELEMENT;
        reading(texture, level);
        if (!direct.has(format)) direct.set(format, layout === gl.RGBA && type !== gl.HALF_FLOAT || gl.getParameter(gl.IMPLEMENTATION_COLOR_READ_FORMAT) === layout && gl.getParameter(gl.IMPLEMENTATION_COLOR_READ_TYPE) === type);
        if (direct.get(format)) return buffer.keep(buffer.size, () => {
          gl.pixelStorei(gl.PACK_ROW_LENGTH, row / many);
          gl.readPixels(x, y, width, height, layout, type, offset);
          gl.pixelStorei(gl.PACK_ROW_LENGTH, 0);
        }, format === bgra ? bytes => {
          buffer.bytes.set(new Uint8Array(bytes));
          swap(buffer.bytes.subarray(offset), row, width, height);
        } : undefined);
        const whole = type === gl.UNSIGNED_BYTE, Wide = whole ? Uint8Array : Float32Array;
        buffer.keep(4 * width * height * Wide.BYTES_PER_ELEMENT, () => gl.readPixels(x, y, width, height, gl.RGBA, whole ? type : gl.FLOAT, 0), bytes => {
          const from = new Wide(bytes), To = type === gl.HALF_FLOAT ? Float16Array : Wide, to = new To(buffer.bytes.buffer, offset);
          for (let j = 0; j < height; j++) for (let i = 0; i < width; i++) for (let k = 0; k < many; k++) to[j * row + many * i + k] = from[4 * (j * width + i) + k];
        });
      });
    }
    copyBufferToBuffer(from: Buffer, start: number, to: Buffer, offset: number, size: number) {
      this.work.push(() => {
        if (!from.drawn) return to.put(offset, from.bytes.subarray(start, start + size));
        const { sheet } = from, { width } = sheet, height = Math.ceil(size / 16 / width);
        reading(sheet);
        to.keep(16 * width * height, () => gl.readPixels(0, 0, width, height, gl.RGBA_INTEGER, gl.UNSIGNED_INT, 0), bytes => to.put(offset, new Uint8Array(bytes, start, size)));
      });
    }
    clearBuffer(buffer: Buffer) { this.work.push(() => buffer.put(0, new Uint8Array(buffer.size))); }
    finish() { return this.work; }
  }

  const bytesOf = (data: Bytes, start = 0, size?: number) => ArrayBuffer.isView(data) ? new Uint8Array(data.buffer, data.byteOffset + start, size ?? data.byteLength - start) : new Uint8Array(data, start, size);
  const queue = {
    writeBuffer(buffer: Buffer, offset: number, data: Bytes, start = 0, count?: number) {
      const step = ArrayBuffer.isView(data) ? data.BYTES_PER_ELEMENT ?? 1 : 1;
      buffer.put(offset, bytesOf(data, start * step, count === undefined ? count : count * step));
    },
    writeTexture({ texture, mipLevel = 0, origin = [0, 0] }: Spot, data: Bytes, { offset = 0, bytesPerRow }: { readonly offset?: number; readonly bytesPerRow: number }, [width, height]: readonly number[]) { texture.write(mipLevel, origin, [width, height], bytesOf(data, offset), bytesPerRow); },
    submit(lists: readonly Work[]) {
      for (const list of lists) for (const work of list) work();
      for (const { texture } of shown) {
        if (!texture) continue;
        const { width, height } = texture;
        reading(texture);
        gl.bindFramebuffer(gl.DRAW_FRAMEBUFFER, null);
        box(false);
        const { drawingBufferWidth: across, drawingBufferHeight: down } = gl;
        gl.blitFramebuffer(0, 0, width, height, 0, down, across, 0, gl.COLOR_BUFFER_BIT, across === width && down === height ? gl.NEAREST : gl.LINEAR);
        gl.bindFramebuffer(gl.DRAW_FRAMEBUFFER, aimed);
      }
      shown.clear();
      if (!lack) return;
      lack = false;
      fails(new Error(full));
    },
    onSubmittedWorkDone: passed,
  };
  function step(kind: string, { module, entryPoint, constants = {} }: Staged): Step {
    const { lines, steps, words } = library;
    const own = steps[words[`${module.mark} ${kind} ${entryPoint} ${JSON.stringify(constants)}`]] ?? fail(`words for ${entryPoint}`);
    return { ...own, text: own.text.map(at => lines[at]).join("\n") };
  }
  async function piped<P extends object>(work: () => Promise<P>) {
    try {
      return { ...await work(), getBindGroupLayout: () => ({}) };
    } catch (error) {
      if (!gl.isContextLost()) fails(error);
      throw error;
    }
  }
  return {
    queue, features: new Set(["float32-filterable", "texture-component-swizzle"]),
    limits: { maxTextureDimension2D: gl.getParameter(gl.MAX_TEXTURE_SIZE), maxBufferSize: 2 ** 28, maxStorageBufferBindingSize: 2 ** 27, maxStorageBuffersInFragmentStage: 0, maxSampledTexturesPerShaderStage: 16 },
    show: (context: { readonly texture?: Texture }) => { shown.add(context); },
    createTexture: (spec: Shape) => new Texture(spec),
    createBuffer: (spec: { readonly size: number }) => new Buffer(spec),
    createSampler: sampler,
    createShaderModule: ({ code }: { readonly code: string }) => ({ mark: marked(bare(code)) }),
    createBindGroupLayout: <T>(spec: T) => spec,
    createPipelineLayout: <T>({ bindGroupLayouts }: { readonly bindGroupLayouts: T }) => bindGroupLayouts,
    createBindGroup: ({ entries }: { readonly entries: readonly { readonly binding: number; readonly resource: object }[] }) => new Map(entries.map(({ binding, resource }) => [binding, resource])),
    createCommandEncoder: () => new Encoder(),
    createRenderPipelineAsync: ({ layout, vertex, fragment, depthStencil: depth }: { readonly layout: Layout; readonly vertex: Staged & { readonly buffers?: readonly Column[] }; readonly fragment?: Staged & { readonly targets: readonly { readonly blend?: Settled["blend"] }[] }; readonly depthStencil?: Settled["depth"] }) => piped(async (): Promise<Drawing> => {
      const all = await made(step("vertex", vertex), fragment ? step("fragment", fragment) : none, layout);
      return { made: all, buffers: vertex.buffers ?? [], depth, blend: fragment?.targets[0]?.blend };
    }),
    createComputePipelineAsync: ({ layout, compute }: { readonly layout: Layout; readonly compute: Staged }) => piped(async (): Promise<Working> => {
      const own = step("compute", compute);
      if (own.images.length) return { step: own, made: [await made(corner, own, layout)] };
      packer();
      return { step: own, made: await Promise.all(own.writes.map(({ name }) => made(own, putter, layout, `#define GEMMA_PUTS_${name}\n`))) };
    }),
    pushErrorScope(kind: string) { scopes.push(kind); },
    async popErrorScope() {
      if (scopes.pop() !== "out-of-memory" || !lack) return null;
      lack = false;
      return { message: full };
    },
    destroy() {},
  };
}

export function webgl(canvas: OffscreenCanvas, words: Words, { lost, fails, less, keep = false }: Listening) {
  const gl = canvas.getContext("webgl2", { preserveDrawingBuffer: keep, antialias: false, depth: false, powerPreference: "high-performance", failIfMajorPerformanceCaveat: true });
  if (!gl?.getExtension("EXT_color_buffer_float") || gl.getParameter(gl.MAX_TEXTURE_SIZE) < WIDE) return null;
  type Card = ReturnType<typeof deviceOf>;
  const waits: (() => void)[] = [], losing = gl.getExtension("WEBGL_lose_context"), wake = () => { for (const go of waits.splice(0)) go(); };
  let wanted = true, closed = false, again: ReturnType<typeof setTimeout> | undefined, end: ((said: Pick<GPUDeviceLostInfo, "reason" | "message">) => void) | undefined;
  canvas.addEventListener("webglcontextlost", event => {
    event.preventDefault();
    context.texture = undefined;
    end?.({ reason: "unknown", message: "" });
    lost(wanted);
  });
  canvas.addEventListener("webglcontextrestored", () => {
    if (wanted) wake(); else leave();
  });
  function leave() {
    wanted = false;
    clearTimeout(again);
    if (!gl?.isContextLost()) losing?.loseContext();
  }
  function enter() {
    wanted = !closed;
    clearTimeout(again);
    if (closed || !gl?.isContextLost()) return;
    losing?.restoreContext();
    again = setTimeout(enter, 500);
  }
  const context = {
    canvas, device: undefined as Card | undefined, texture: undefined as ReturnType<Card["createTexture"]> | undefined,
    configure({ device }: { readonly device: Card }) {
      this.unconfigure();
      this.device = device;
    },
    unconfigure() {
      this.texture?.destroy();
      this.texture = undefined;
    },
    getCurrentTexture() {
      const { width, height } = canvas, { device = fail("device") } = this;
      if (this.texture?.width !== width || this.texture.height !== height) {
        this.unconfigure();
        this.texture = device.createTexture({ size: [width, height], format: "rgba8unorm" });
      }
      device.show(this);
      return this.texture;
    },
  };
  async function requestAdapter() {
    const card = gl as WebGL2RenderingContext;
    while (card.isContextLost()) {
      if (closed) return null;
      await new Promise<void>(done => waits.push(done));
    }
    try {
      const device = Object.assign(deviceOf(card, words, { fails, less }), { lost: new Promise(done => { end = done; }) });
      return { info: {}, limits: device.limits, requestDevice: async () => device };
    } catch (error) {
      if (!card.isContextLost()) fails(error);
      throw error;
    }
  }
  return {
    onto: { context: context as object as GPUCanvasContext, format: "rgba8unorm" } as Canvas & { readonly context: GPUCanvasContext },
    webgpu: () => ({ globals, create: () => ({ requestAdapter }) }),
    get here() { return !gl.isContextLost(); },
    leave, enter,
    close() {
      closed = true;
      leave();
      wake();
    },
  };
}
