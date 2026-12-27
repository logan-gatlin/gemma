import type { Shape } from "./shapes.js";

interface Lens { from: number[]; to: number[]; pin: number[]; at: number[]; unit: number; wide: number; high: number; deep?: number }
export interface Lighting {
  toSun?: number[]; soft?: number; bounds: number[][]; sun?: number; air?: number;
  ground: number[]; shade?: number[]; fades?: [number, number, number]; dark?: number; under?: number[];
}
export interface Settings { suns?: number; airs?: number; most?: number; clear?: number; maps?: number[]; lifts?: number[] }
interface Material { low?: Shape; round?: number; gloss?: number; skin?: number; marks?: WebGLTexture | null; wave?: number; casts?: boolean }
export type Stage = NonNullable<Awaited<ReturnType<typeof stage>>>;
export type Scene = ReturnType<Stage["scene"]>;

const MOST = 28, TURN = 2.399963, GOLD = 0.618034;
const HEAD = `#version 300 es
precision highp float; precision highp int; precision highp sampler2D; precision highp sampler2DArray; precision highp sampler2DArrayShadow;
`;
const BODY = `${HEAD}
layout(location=0) in vec3 spot; layout(location=1) in vec3 way; layout(location=2) in vec3 move; layout(location=3) in vec4 turn; layout(location=4) in vec3 size; layout(location=5) in vec4 tint;
uniform mat4 eye; uniform float round; uniform vec2 nudge, wave; out vec3 at, normal, own; flat out vec4 color;
vec3 spin(vec3 v) { return v + 2.0 * cross(turn.xyz, cross(turn.xyz, v) + turn.w * v); }
void main() {
  vec3 s = max(size, vec3(1e-5)); float r = min(round, 0.5 * min(s.x, min(s.y, s.z)));
  at = move + spin(round > 0.0 ? spot * (s - 2.0 * r) + way * r : spot * s);
  normal = spin(round > 0.0 ? way : normalize(way / s)); own = spot; color = tint;
  float down = -spot.y; at.xz += wave.x * down * vec2(sin(5.0 * down - 2.6 * wave.y + tint.a), cos(4.0 * down - 2.1 * wave.y + 1.7 * tint.a));
  gl_Position = eye * vec4(at, 1); gl_Position.xy += nudge * gl_Position.w;
}`;
const LIGHT = `
uniform sampler2DArrayShadow suns, airs; uniform mat4x3 sunTo[SUNS], airTo[AIRS]; uniform vec3 sunWay[SUNS]; uniform vec4 airWay[AIRS];
in vec3 at, normal, own; flat in vec4 color; out vec4 ink;
float day(vec3 n) { vec4 p = vec4(at + n * LIFTS.x, 1); float all = 0.0; for (int i = 0; i < SUNS; i++) { float d = dot(n, sunWay[i]); if (d > 0.0) { vec3 s = sunTo[i] * p; all += d * mix(CLEAR, 1.0, texture(suns, vec4(s.xy, float(i), s.z))); } } return all / float(SUNS); }
vec2 air(vec3 n) { vec4 p = vec4(at + n * LIFTS.y, 1); vec2 all = vec2(0); for (int i = 0; i < AIRS; i++) { float d = dot(n, airWay[i].xyz) * airWay[i].w; if (d > 0.0) { vec3 s = airTo[i] * p; all += d * vec2(texture(airs, vec4(s.xy, float(i), s.z)), 1); } } return all; }`;
const FACE = `${LIGHT}
uniform vec3 from, toSun, across, sun, ground; uniform float gloss, skin; uniform bool marked; uniform sampler2DArray marks;
vec3 linear(vec3 c) { return pow(c, vec3(2.2)); }
vec3 room(vec3 r, float rough, float sees) {
  float e = 0.05 + rough * 0.7, ahead = dot(r, toSun); vec2 q = vec2(dot(r, across), dot(r, cross(toSun, across))) / max(ahead, 0.001);
  float lamp = ahead > 0.0 ? smoothstep(0.42 + e, 0.42 - e, abs(q.x)) * smoothstep(0.30 + e, 0.30 - e, abs(q.y)) : 0.0;
  vec3 open = mix(vec3(0.42), vec3(0.95, 0.98, 1.05), smoothstep(-0.05, 0.9, r.y));
  return mix(ground * 0.6, open, smoothstep(-0.08 - rough, 0.08 + rough, r.y)) + lamp * sees * mix(9.0, 1.6, rough) * vec3(1, 0.98, 0.94);
}
void main() {
  vec3 n = normalize(normal), look = normalize(from - at); vec2 sky = air(n);
  float bright = day(n), open = sky.y > 0.001 ? sky.x / sky.y : 1.0, sees = clamp(bright / max(dot(n, toSun), 0.08), 0.0, 1.0), rough = 1.0 - gloss, low = 0.5 - 0.5 * n.y;
  vec3 base = linear(color.rgb);
  if (marked && own.z > 0.0) base = mix(base, dot(color.rgb, vec3(0.3, 0.59, 0.11)) > 0.5 ? vec3(0.007, 0.008, 0.011) : vec3(0.93, 0.84, 0.69), texture(marks, vec3(own.xy * vec2(0.5, -1.0) / 0.78 + 0.5, color.a)).r);
  vec3 many = open / (1.0 - base * (1.0 - open) * 0.8);
  vec3 light = sun * bright + vec3(0.95, 0.99, 1.05) * sky.y * many + ground * low * mix(0.25, 1.0, smoothstep(0.0, 1.4, at.y)) * many + base * 0.07;
  light += skin * (sun * max(0.0, 0.35 - dot(n, toSun)) * 0.42 + 0.1);
  float rim = pow(1.0 - clamp(dot(n, look), 0.0, 1.0), 5.0), back = mix(0.04, 0.9, rim) * mix(0.35, 1.0, gloss);
  vec3 all = base * light * (1.0 - back) + back * room(reflect(-look, n), rough, sees) * mix(0.25, 1.0, open);
  all = mix(all, 0.8 + 0.2 * (1.0 - exp((0.8 - all) / 0.2)), step(0.8, all));
  ink = vec4(all, 1);
}`;
const FLOOR = `${LIGHT}
uniform vec3 shade; uniform vec4 fades; uniform float power, whole;
void main() { vec3 n = vec3(0, 1, 0); float a = min(1.0, fades.w * (1.0 - pow(clamp((power * day(n) + air(n).x) / whole, 0.0, 1.0), 0.4545))) * smoothstep(1.0, 0.72, abs(at.x) / fades.x) * smoothstep(1.0, fades.z, abs(at.z) / fades.y); ink = vec4(shade * a, a); }`;
const NONE = `#version 300 es
precision lowp float; void main() {}`;
const FULL = `#version 300 es
out vec2 uv; void main() { uv = vec2(gl_VertexID == 1 ? 2 : 0, gl_VertexID == 2 ? 2 : 0); gl_Position = vec4(uv * 2.0 - 1.0, 0, 1); }`;
const COPY = `${HEAD}
in vec2 uv; out vec4 ink; uniform sampler2D all; uniform float part; void main() { ink = texture(all, uv * part); }`;
const SHOW = `${HEAD}
in vec2 uv; out vec4 ink; uniform sampler2D all; uniform float part; uniform vec4 under;
void main() {
  vec2 size = vec2(textureSize(all, 0)); vec4 c = texture(all, min(uv * part, (floor(size * part) - 0.5) / size)); if (c.a < 0.002) { ink = under; return; }
  float grain = (fract(52.9829189 * fract(dot(gl_FragCoord.xy, vec2(0.06711056, 0.00583715)))) - 0.5) / 255.0;
  vec3 rgb = c.rgb / c.a; ink = clamp(vec4(pow(rgb, vec3(0.4545)) * c.a + grain * c.a, c.a + grain), 0.0, 1.0); ink += under * (1.0 - ink.a);
}`;

const less = (a: number[], b: number[]) => a.map((n, i) => n - b[i]), dot = (a: number[], b: number[]) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2], cross = (a: number[], b: number[]) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
const unit = (a: number[]) => { const far = Math.hypot(...a); return a.map(n => n / far); }, whole = (n: number) => n - Math.floor(n);
const times = (a: number[], b: number[]) => Array.from({ length: 16 }, (_, i) => [0, 1, 2, 3].reduce((sum, k) => sum + a[i % 4 + 4 * k] * b[k + 4 * (i >> 2)], 0));
export function camera({ from, to, pin, at: [px, py], unit: size, wide, high, deep = 60 }: Lens) {
  const z = unit(less(from, to)), x = unit(cross([0, 1, 0], z)), y = cross(z, x), view = [x[0], y[0], z[0], 0, x[1], y[1], z[1], 0, x[2], y[2], z[2], 0, -dot(x, from), -dot(y, from), -dot(z, from), 1];
  const [a, b, c] = [0, 1, 2].map(k => view[k] * pin[0] + view[4 + k] * pin[1] + view[8 + k] * pin[2] + view[12 + k]), far = -c, sx = 2 * size * far / wide, sy = 2 * size * far / high, near = Math.max(0.5, far - deep), end = far + deep;
  return { from, eye: times([sx, 0, 0, 0, 0, sy, 0, 0, sx * a / far - (2 * px / wide - 1), sy * b / far - (1 - 2 * py / high), (end + near) / (near - end), -1, 0, 0, 2 * end * near / (near - end), 0], view) };
}
export const around = ([x, y, z]: number[], far: number, turn: number, up: number) => [x + far * Math.sin(turn) * Math.cos(up), y + far * Math.sin(up), z + far * Math.cos(turn) * Math.cos(up)];

export async function stage(canvas: OffscreenCanvas, { suns: SUNS = 10, airs: AIRS = 14, most: limit = 8.4e6, clear = 0, maps: sizes = [1024, 512], lifts = [0.03, 0.06] }: Settings, size: () => { width: number; height: number }) {
  const context = canvas.getContext("webgl2", { alpha: true, antialias: false, depth: false, powerPreference: "high-performance" });
  if (!context) return null;
  const gl = context;
  const fine = !!gl.getExtension("EXT_color_buffer_float") || !!gl.getExtension("EXT_color_buffer_half_float");
  const program = (head: string, body: string) => {
    const made = gl.createProgram();
    for (const [kind, text] of [[gl.VERTEX_SHADER, head], [gl.FRAGMENT_SHADER, body]] as const) { const one = gl.createShader(kind)!; gl.shaderSource(one, text); gl.compileShader(one); gl.attachShader(made, one); }
    gl.linkProgram(made);
    return { made, at: (name: string) => gl.getUniformLocation(made, name) };
  };
  const many = `${HEAD}const int SUNS = ${SUNS}, AIRS = ${AIRS}; const float CLEAR = ${clear.toFixed(3)}; const vec2 LIFTS = vec2(${lifts.map(n => n.toFixed(3))});`, all = { face: program(BODY, many + FACE), floor: program(BODY, many + FLOOR), none: program(BODY, NONE), copy: program(FULL, COPY), show: program(FULL, SHOW) };
  const later = gl.getExtension("KHR_parallel_shader_compile");
  while (later && Object.values(all).some(({ made }) => !gl.getProgramParameter(made, later.COMPLETION_STATUS_KHR))) await new Promise(done => setTimeout(done, 8));
  for (const one of Object.values(all)) {
    if (!gl.getProgramParameter(one.made, gl.LINK_STATUS)) { if (gl.isContextLost()) return null; throw new Error(gl.getProgramInfoLog(one.made) || [...gl.getAttachedShaders(one.made)!].map(shader => gl.getShaderInfoLog(shader)).join("\n")); }
    const ask = one.at, known = new Map<string, WebGLUniformLocation | null>();
    one.at = name => { if (!known.has(name)) known.set(name, ask(name)); return known.get(name)!; };
  }
  const depth = (size: number, count: number) => {
    const map = gl.createTexture(), frames = Array.from({ length: count }, () => gl.createFramebuffer());
    gl.bindTexture(gl.TEXTURE_2D_ARRAY, map);
    gl.texStorage3D(gl.TEXTURE_2D_ARRAY, 1, gl.DEPTH_COMPONENT24, size, size, count);
    for (const [key, value] of [[gl.TEXTURE_MIN_FILTER, gl.LINEAR], [gl.TEXTURE_MAG_FILTER, gl.LINEAR], [gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE], [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE], [gl.TEXTURE_COMPARE_MODE, gl.COMPARE_REF_TO_TEXTURE], [gl.TEXTURE_COMPARE_FUNC, gl.LEQUAL]]) gl.texParameteri(gl.TEXTURE_2D_ARRAY, key, value);
    for (const [i, frame] of frames.entries()) { gl.bindFramebuffer(gl.FRAMEBUFFER, frame); gl.framebufferTextureLayer(gl.FRAMEBUFFER, gl.DEPTH_ATTACHMENT, map, 0, i); }
    return { map, frames, size };
  };
  const maps = [depth(sizes[0], SUNS), depth(sizes[1], AIRS)], picture = gl.createFramebuffer(), flat = gl.createFramebuffer(), sum = gl.createFramebuffer();
  let room: { w: number; h: number; wide: number; high: number }, textures: WebGLTexture[] = [], buffers: WebGLRenderbuffer[] = [];
  const plate = (format: number, w: number, h: number, frame: WebGLFramebuffer) => {
    const made = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, made); gl.texStorage2D(gl.TEXTURE_2D, 1, format, w, h);
    for (const [key, value] of [[gl.TEXTURE_MIN_FILTER, gl.LINEAR], [gl.TEXTURE_MAG_FILTER, gl.LINEAR], [gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE], [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE]]) gl.texParameteri(gl.TEXTURE_2D, key, value);
    gl.bindFramebuffer(gl.FRAMEBUFFER, frame); gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, made, 0);
    return made;
  };
  function fit() {
    const { width: wide, height: high } = size(), by = Math.min(devicePixelRatio, 2.5, Math.sqrt(limit / Math.max(1, wide * high))), w = Math.max(1, Math.round(wide * by)), h = Math.max(1, Math.round(high * by));
    if (!room || room.w !== w || room.h !== h) {
      canvas.width = w; canvas.height = h;
      for (const one of textures) gl.deleteTexture(one);
      for (const one of buffers) gl.deleteRenderbuffer(one);
      buffers = [[gl.SRGB8_ALPHA8, gl.COLOR_ATTACHMENT0], [gl.DEPTH_COMPONENT24, gl.DEPTH_ATTACHMENT]].map(([format, place]) => {
        const one = gl.createRenderbuffer(); gl.bindRenderbuffer(gl.RENDERBUFFER, one); gl.renderbufferStorageMultisample(gl.RENDERBUFFER, 4, format, w, h);
        gl.bindFramebuffer(gl.FRAMEBUFFER, picture); gl.framebufferRenderbuffer(gl.FRAMEBUFFER, place, gl.RENDERBUFFER, one);
        return one;
      });
      textures = [plate(gl.SRGB8_ALPHA8, w, h, flat), ...fine ? [plate(gl.RGBA16F, w, h, sum)] : []];
    }
    return room = { w, h, wide, high };
  }

  const attribute = (place: number, size: number, buffer: WebGLBuffer, stride = 0, from = 0, each = 0) => { gl.bindBuffer(gl.ARRAY_BUFFER, buffer); gl.enableVertexAttribArray(place); gl.vertexAttribPointer(place, size, gl.FLOAT, false, stride, from); gl.vertexAttribDivisor(place, each); };
  const shaped = ({ spots, ways }: Shape, each: WebGLBuffer) => {
    const vao = gl.createVertexArray(), own = [spots, ways].map(data => { const buffer = gl.createBuffer(); gl.bindBuffer(gl.ARRAY_BUFFER, buffer); gl.bufferData(gl.ARRAY_BUFFER, data, gl.STATIC_DRAW); return buffer; });
    gl.bindVertexArray(vao);
    attribute(0, 3, own[0]); attribute(1, 3, own[1]);
    for (const [place, size, from] of [[2, 3, 0], [3, 4, 3], [4, 3, 7], [5, 4, 10]]) attribute(place, size, each, 56, from * 4, 1);
    return { vao, own, corners: spots.length / 3 };
  };
  const put = ({ vao, corners }: ReturnType<typeof shaped>, number: number) => { if (!corners) return; gl.bindVertexArray(vao); gl.drawArraysInstanced(gl.TRIANGLES, 0, corners, number); };
  function scene({ toSun = [-0.46, 1, 1.05], soft = 0.13, bounds, sun = 0.86, air = 0.5, ground, shade, fades = [1e5, 1e5, 0.4], dark = 1.25, under = [0, 0, 0, 0] }: Lighting) {
    const light = unit(toSun), across = unit(cross([0, 1, 0], light)), above = cross(light, across), things: ReturnType<typeof add>[] = [];
    let count = 0, view: ReturnType<typeof camera> & { nudge?: number[] }, scale = 1, time = 0;
    const [least, most] = bounds, corners = Array.from({ length: 8 }, (_, i) => [0, 1, 2].map(k => (i >> k & 1 ? most : least)[k]));
    function lamp(way: number[]) {
      const x = unit(cross(Math.abs(way[1]) > 0.99 ? [0, 0, 1] : [0, 1, 0], way)), y = cross(way, x), axes = [x, y, way.map(n => -n)];
      const [a, b, c] = axes.map(axis => { const spots = corners.map(corner => dot(corner, axis)), low = Math.min(...spots), high = Math.max(...spots), pad = (high - low) * 0.01; return { by: 1 / (high - low + 2 * pad), low: low - pad }; });
      const cells = [0, 1, 2].flatMap(k => [a.by * x[k], b.by * y[k], c.by * axes[2][k]]).concat(-a.low * a.by, -b.low * b.by, -c.low * c.by);
      return { cells, eye: [0, 1, 2, 3].flatMap(k => [...cells.slice(k * 3, k * 3 + 3).map(n => k < 3 ? 2 * n : 2 * n - 1), k < 3 ? 0 : 1]) };
    }
    const sets = new Map<number, { suns: number[][]; airs: number[][]; whole: number; maps: ReturnType<typeof lamp>[][] }>();
    function lamps(turn: number) {
      if (!sets.has(turn)) {
        const slip = whole(0.5 + turn * GOLD);
        const suns = Array.from({ length: SUNS }, (_, i) => { const far = soft * Math.sqrt((i + slip) / SUNS), a = i * TURN + turn * 1.7; return unit(light.map((n, k) => n + across[k] * far * Math.cos(a) + above[k] * far * Math.sin(a))); });
        const airs = Array.from({ length: AIRS }, (_, i) => { const y = 0.04 + 0.96 * (i + slip) / AIRS, a = i * TURN + turn * 2.1, flat = Math.sqrt(1 - y * y); return [flat * Math.cos(a), y, flat * Math.sin(a)]; });
        const weight = airs.map(way => 0.6 + 0.4 * way[1] + 0.45 * Math.max(0, dot(way, unit([light[0], 0, light[2]])))), up = airs.reduce((sum, way, i) => sum + way[1] * weight[i], 0);
        sets.set(turn, { suns, airs: airs.map((way, i) => [...way, weight[i] * air / up]), whole: suns.reduce((sum, way) => sum + way[1], 0) / SUNS * sun + air, maps: [suns, airs].map(list => list.map(lamp)) });
      }
      return sets.get(turn)!;
    }
    function add(shape: Shape, number: number, { low, round = 0, gloss = 0.7, skin = 0, marks = null, wave = 0, casts = true }: Material = {}) {
      const data = new Float32Array(number * 14), each = gl.createBuffer();
      gl.bindBuffer(gl.ARRAY_BUFFER, each); gl.bufferData(gl.ARRAY_BUFFER, data.byteLength, gl.DYNAMIC_DRAW);
      const full = shaped(shape, each), thing = {
        full, low: low ? shaped(low, each) : full, round, gloss, skin, marks, wave, casts, number, fresh: true,
        set(i: number, move: number[], turn: number[], size: number[], tint: number[], mark = 0) { const at = i * 14; data.set(move, at); data.set(turn, at + 3); data.set(size, at + 7); data.set(tint, at + 10); data[at + 13] = mark; thing.fresh = true; },
        shape({ spots, ways }: Shape) { for (const [i, body] of [spots, ways].entries()) { gl.bindBuffer(gl.ARRAY_BUFFER, full.own[i]); gl.bufferData(gl.ARRAY_BUFFER, body, gl.DYNAMIC_DRAW); } full.corners = spots.length / 3; },
        send() { if (!thing.fresh) return; gl.bindBuffer(gl.ARRAY_BUFFER, each); gl.bufferSubData(gl.ARRAY_BUFFER, 0, data); thing.fresh = false; },
      };
      things.push(thing);
      return thing;
    }
    const floor = add({ spots: new Float32Array([-1, 0, -1, -1, 0, 1, 1, 0, 1, -1, 0, -1, 1, 0, 1, 1, 0, -1]), ways: new Float32Array(Array(6).fill([0, 1, 0]).flat()) }, 1);
    things.pop();
    floor.set(0, [0, 0, 0], [0, 0, 0, 1], [90, 1, 90], [0, 0, 0]);
    const lit = ({ made, at }: ReturnType<typeof program>, set: ReturnType<typeof lamps>) => {
      gl.useProgram(made);
      gl.uniformMatrix4fv(at("eye"), false, view.eye); gl.uniform2fv(at("nudge"), view.nudge!);
      gl.uniform1i(at("suns"), 0); gl.uniform1i(at("airs"), 1); gl.uniform1i(at("marks"), 2);
      gl.uniformMatrix4x3fv(at("sunTo"), false, set.maps[0].flatMap(({ cells }) => cells)); gl.uniformMatrix4x3fv(at("airTo"), false, set.maps[1].flatMap(({ cells }) => cells));
      gl.uniform3fv(at("sunWay"), set.suns.flat()); gl.uniform4fv(at("airWay"), set.airs.flat());
    };
    function render() {
      const set = lamps(count), w = Math.round(room.w * scale), h = Math.round(room.h * scale);
      gl.disable(gl.BLEND); gl.enable(gl.DEPTH_TEST); gl.enable(gl.CULL_FACE); gl.depthMask(true);
      for (const thing of things) thing.send();
      floor.send();
      gl.useProgram(all.none.made); gl.uniform2f(all.none.at("nudge"), 0, 0);
      gl.enable(gl.POLYGON_OFFSET_FILL); gl.polygonOffset(1.5, 3);
      for (const [m, { frames, size }] of maps.entries()) for (const [i, frame] of frames.entries()) {
        gl.bindFramebuffer(gl.FRAMEBUFFER, frame); gl.viewport(0, 0, size, size); gl.clear(gl.DEPTH_BUFFER_BIT);
        gl.uniformMatrix4fv(all.none.at("eye"), false, set.maps[m][i].eye);
        for (const thing of things) if (thing.casts) { gl.uniform1f(all.none.at("round"), thing.round); gl.uniform2f(all.none.at("wave"), thing.wave, time); put(thing.low, thing.number); }
      }
      gl.disable(gl.POLYGON_OFFSET_FILL);
      gl.bindFramebuffer(gl.FRAMEBUFFER, picture); gl.viewport(0, 0, w, h); gl.clearColor(0, 0, 0, 0); gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
      for (const [i, { map }] of maps.entries()) { gl.activeTexture(gl.TEXTURE0 + i); gl.bindTexture(gl.TEXTURE_2D_ARRAY, map); }
      view.nudge = count ? [(whole(0.5 + count * 0.7548777) - 0.5) * 2 / w, (whole(0.5 + count * 0.5698403) - 0.5) * 2 / h] : [0, 0];
      lit(all.face, set);
      const { at } = all.face;
      gl.uniform3fv(at("from"), view.from); gl.uniform3fv(at("toSun"), light); gl.uniform3fv(at("across"), across);
      gl.uniform3fv(at("sun"), [sun, sun * 0.965, sun * 0.9]); gl.uniform3fv(at("ground"), ground);
      for (const thing of things) {
        gl.uniform1f(at("round"), thing.round); gl.uniform2f(at("wave"), thing.wave, time); gl.uniform1f(at("gloss"), thing.gloss); gl.uniform1f(at("skin"), thing.skin); gl.uniform1i(at("marked"), thing.marks ? 1 : 0);
        gl.activeTexture(gl.TEXTURE2); gl.bindTexture(gl.TEXTURE_2D_ARRAY, thing.marks);
        put(thing.full, thing.number);
      }
      if (shade) {
        lit(all.floor, set);
        gl.uniform1f(all.floor.at("round"), 0); gl.uniform1f(all.floor.at("power"), sun); gl.uniform1f(all.floor.at("whole"), set.whole); gl.uniform3fv(all.floor.at("shade"), shade); gl.uniform4f(all.floor.at("fades"), ...fades, dark);
        gl.enable(gl.BLEND); gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA); gl.depthMask(false);
        put(floor.full, 1);
      }
      gl.depthMask(true); gl.disable(gl.DEPTH_TEST); gl.disable(gl.CULL_FACE); gl.disable(gl.BLEND);
      gl.bindFramebuffer(gl.READ_FRAMEBUFFER, picture); gl.bindFramebuffer(gl.DRAW_FRAMEBUFFER, flat);
      gl.blitFramebuffer(0, 0, w, h, 0, 0, w, h, gl.COLOR_BUFFER_BIT, gl.NEAREST);
      gl.activeTexture(gl.TEXTURE0); gl.bindTexture(gl.TEXTURE_2D_ARRAY, null); gl.bindVertexArray(null);
      const pass = ({ made, at }: ReturnType<typeof program>, map: WebGLTexture, part: number) => { gl.useProgram(made); gl.bindTexture(gl.TEXTURE_2D, map); gl.uniform1i(at("all"), 0); gl.uniform1f(at("part"), part); gl.uniform4fv(at("under"), under); gl.viewport(0, 0, room.w, room.h); gl.drawArrays(gl.TRIANGLES, 0, 3); };
      if (fine && scale === 1) {
        gl.bindFramebuffer(gl.FRAMEBUFFER, sum); gl.enable(gl.BLEND); gl.blendColor(0, 0, 0, 1 / (count + 1)); gl.blendFunc(gl.CONSTANT_ALPHA, gl.ONE_MINUS_CONSTANT_ALPHA);
        pass(all.copy, textures[0], 1);
        gl.disable(gl.BLEND);
      }
      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
      pass(all.show, textures[fine && scale === 1 ? 1 : 0], scale);
    }
    return {
      add,
      draw(seen: ReturnType<typeof camera>, by = 1, now = 0) { view = seen; count = 0; scale = by; time = now; render(); },
      refine() { if (!view || !fine || count >= MOST) return false; count = scale === 1 ? count + 1 : 0; scale = 1; render(); return count < MOST; },
    };
  }
  return {
    gl, fit, scene,
    marks<T>(size: [number, number], words: T[], paint: (pen: OffscreenCanvasRenderingContext2D, word: T, size: [number, number]) => void) {
      const map = gl.createTexture(), pen = new OffscreenCanvas(...size).getContext("2d", { willReadFrequently: true })!;
      gl.bindTexture(gl.TEXTURE_2D_ARRAY, map); gl.texStorage3D(gl.TEXTURE_2D_ARRAY, Math.floor(Math.log2(Math.max(...size))) + 1, gl.R8, size[0], size[1], words.length);
      gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);
      for (const [i, word] of words.entries()) {
        pen.fillStyle = "#000"; pen.fillRect(0, 0, ...size); pen.fillStyle = "#fff"; paint(pen, word, size);
        const { data } = pen.getImageData(0, 0, ...size), one = new Uint8Array(size[0] * size[1]);
        for (let k = 0; k < one.length; k++) one[k] = data[k * 4];
        gl.texSubImage3D(gl.TEXTURE_2D_ARRAY, 0, 0, 0, i, size[0], size[1], 1, gl.RED, gl.UNSIGNED_BYTE, one);
      }
      gl.generateMipmap(gl.TEXTURE_2D_ARRAY);
      const sharp = gl.getExtension("EXT_texture_filter_anisotropic");
      if (sharp) gl.texParameterf(gl.TEXTURE_2D_ARRAY, sharp.TEXTURE_MAX_ANISOTROPY_EXT, 8);
      for (const [key, value] of [[gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR], [gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE], [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE]]) gl.texParameteri(gl.TEXTURE_2D_ARRAY, key, value);
      return map;
    },
  };
}
