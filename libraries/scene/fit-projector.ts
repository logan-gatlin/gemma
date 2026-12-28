import { array, boolean, dense, input, node, number, optional, output, setting, struct, texture, vector, type Pull, type Sets, type Vector2 } from "@gemma/core";
import { clamp, exporting, grid, memo, vectors } from "@gemma/core/internal.ts";
import { compute, isPicture } from "@gemma/graphics/pass.ts";
import { extent, pixels, sizePort } from "@gemma/graphics/size.ts";
import { canvas, field, plate, readout, type Pen } from "@gemma/ui";
import { fitProjector, type Match } from "./calibration.ts";
import { modelView, picker, room, type Model } from "./landmarks.ts";
import { spin, viewSetting } from "./orbit.ts";
import { mount } from "./panels.ts";
import { thingsShape } from "./shapes.ts";
import { cameraShape, optics, project, viewOf } from "./view.ts";

const { width, height } = room, { hypot, min, round } = Math, { minus } = vectors;
const inks = ["#ffac62", "#54e3cf", "#9aacf9", "#ff8295", "#c7e776", "#e7a0ff", "#ffdf7a", "#6bc8ff"];
const ink = (i: number) => inks[i % inks.length];
const crosshair = `@group(0) @binding(0) var<storage, read> spot: vec4f;
@group(0) @binding(1) var mark: texture_storage_2d<rgba16float, write>;
@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3u) {
  if (any(id.xy >= textureDimensions(mark))) { return; }
  let p = abs(vec2f(id.xy) + 0.5 - spot.xy);
  let r = length(p);
  let side = min(p.x, p.y);
  let ring = abs(r - 16.0 * spot.z) < 1.5 * spot.z;
  let lines = side < spot.z && r < 32.0 * spot.z;
  let color = select(vec3f(0.0, 1.0, 0.55), vec3f(1.0), lines);
  textureStore(mark, id.xy, select(vec4f(0), vec4f(color, 1), lines || ring));
}`;
function target([width, height]: Vector2, { pixel }: Match) {
  return compute({
    width, height, code: crosshair, buffers: [Float32Array.of(...pixel, Math.max(1, height / 1080), 0)], targets: { mark: "rgba16f" },
  }).mark;
}

function pin(p: Pen, [x, y]: Vector2, i: number, selected: number, onDrag: Sets, onRightPress: Sets) {
  const chosen = i === selected, color = ink(i);
  if (chosen) {
    p.circle(x, y, 12, { stroke: "#071413", width: 3 });
    p.circle(x, y, 12, { stroke: color, width: 1.5 });
  }
  p.circle(x, y, 8, { fill: "#07141350", stroke: "#071413", width: 4 });
  p.circle(x, y, 8, { stroke: color, width: 2, cursor: "grab", onDrag, onRightPress });
  p.circle(x, y, 1.8, { fill: color, stroke: "#071413", width: 1 });
}

const selectedOf = (selected: number, matches: readonly unknown[]) => min(selected, matches.length - 1);
const within = ([x, y]: Vector2, [w, h]: Vector2): Vector2 => [clamp(x, 0.5, w - 0.5), clamp(y, 0.5, h - 0.5)];

function resized(matches: readonly Match[], [w, h]: Vector2, frame: Vector2) {
  if (w === frame[0] && h === frame[1]) return matches;
  return matches.map(({ point, pixel: [x, y] }) => ({ point, pixel: within([x * frame[0] / w, y * frame[1] / h], frame) }));
}

const holding = (height: number) => ({ held, x, y }: Pull) => held && x >= 0 && x <= width && y >= 0 && y <= height;
const grabbed = holding(height);

export default node({
  name: "Fit Projector",
  description: "Pick landmarks on a model and drag the matching marks in the projector picture to fit a camera",
  tags: ["projection mapping", "calibration", "align", "3D", "camera", "perspective", "lens shift", "landmarks"],
  accent: "#8fd0c0",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round">
    <path d="M2 4l5-2 5 2-5 2zM2 4v6l5 2V6m5-2v3"/><circle cx="12" cy="12" r="3.2"/><path d="M12 6.5v3M12 14.5v3M6.5 12h3m5 0h3"/>
  </svg>`,
  settings: {
    view: viewSetting, selected: setting(number({ min: 0, step: 1 }), 0),
    pairs: setting(array(struct({ point: vector(3), pixel: vector(2) })), []),
    basis: setting(vector(2), optics.frame), saved: setting(cameraShape), holding: setting(boolean(), false),
  },
  inputs: {
    model: input(optional(thingsShape), null, "The mesh or objects to turn and pick points on with the mouse."),
    size: { ...sizePort, words: "The projector resolution, or a picture of the same size to line the marks up with." },
  },
  outputs: {
    camera: output(cameraShape, "The last camera fitted to at least six points, for Render."),
    mark: output(texture(), "Show a crosshair on the projector while holding or nudging a mark."),
  },
  execute({ pairs, basis, selected, size, saved, holding }, last) {
    const frame: Vector2 = pixels(size) ?? last.frame ?? basis;
    const same = frame.every((n, i) => n === last.frame?.[i]) && pairs === last.pairs && basis === last.basis;
    const matches = same ? last.matches as readonly Match[] : resized(dense(pairs), basis, frame);
    const changed = matches.length && frame[0] * basis[1] !== frame[1] * basis[0];
    const fit: ReturnType<typeof fitProjector> = same ? last.fit : changed
      ? { camera: null, fault: "Picture shape changed. Check the marks" } : fitProjector(matches, frame);
    const previous = saved ?? last.camera;
    const retained = !fit.camera && previous && previous.frame[0] * frame[1] === previous.frame[1] * frame[0];
    const chosen = matches[selectedOf(selected, matches)];
    const active = holding && (last.holding === false || last.mark) && !exporting();
    return {
      camera: retained ? { ...previous, frame } : fit.camera, frame, fit, matches,
      fault: retained ? `Last camera · ${fit.fault}` : fit.fault, excluded: fit.excluded,
      mark: active && chosen ? same && last.selected === selected && last.mark || target(frame, chosen) : null,
      picture: ({ model, view }) => modelView(model, view),
    };
  },
  display({ pairs, basis, selected, saved, view, size }, { picture, camera, frame = optics.frame, fault, excluded, error }) {
    const matches = resized(dense(pairs), basis, frame), chosen = selectedOf(selected, matches), current = matches[chosen];
    const fitted = camera && viewOf(camera), model: Model = picture, surface = model && picker(model);
    const projected = matches.map(({ point }) => fitted && project(fitted, point).position);
    const remove = (i: number) => ({ basis: frame, pairs: matches.toSpliced(i, 1), selected: Math.max(0, min(i, matches.length - 2)), saved: camera });
    const place = (i: number, pixel: Vector2) => matches.with(i, { point: matches[i].point, pixel: within(pixel, frame) });
    const order = matches.map((_, i) => i).filter(i => i !== chosen);
    if (current) order.push(chosen);
    const modelPane = canvas(width, height, p => {
      p.rect(0, 0, width, height, "glass");
      if (!model) return void p.show(current ? "Model missing. Your points are saved" : "Connect a model to pick points", 0, 0, width, height, { color: "quiet" });
      p.show(model.image, 0, 0, width, height);
      if (!surface) return;
      const click = ({ dx, dy }: Pull) => hypot(dx, dy) < 3;
      const turn = spin(view).view as (pull: Pull) => Vector2;
      const add = memo((pull: Pull) => {
        if (pull.held || !click(pull)) return pairs;
        const { x, y } = pull.from, point = surface.pick([x, y]);
        if (!point) return pairs;
        const at = fitted && project(fitted, point);
        const [u, v] = project(model.camera, point).position;
        const pixel = at?.state === "visible" ? at.position : within([u / width * frame[0], v / height * frame[1]], frame);
        return [...matches, { point, pixel }];
      });
      p.rect(0, 0, width, height, { cursor: "crosshair", onDrag: {
        view: pull => click(pull) ? view : turn(pull), pairs: add, basis: pull => add(pull) === pairs ? basis : frame,
        selected: pull => add(pull) === pairs ? selected : matches.length, saved: pull => add(pull) === pairs ? saved : camera,
      } });
      for (const i of order) {
        const at = surface.visible(matches[i].point);
        if (at) pin(p, at, i, chosen, { selected: i, holding: grabbed }, remove(i));
      }
    }).ports({ input: "model", output: "camera" });
    const projector = canvas(width, height, p => {
      const { left, top, w, h, scale, at, from } = mount({ frame }, room);
      p.rect(0, 0, width, height, "glass");
      if (isPicture(size)) p.show(size, left, top, w, h);
      else grid(p, left, top, left + w, top + h, 8, 6);
      p.rect(left, top, w, h, { stroke: "bright", width: 1, cursor: "crosshair", onDrag: current && {
        basis: frame, holding: grabbed, pairs: ({ from: origin, dx, dy }) => place(chosen, from([origin.x + dx, origin.y + dy])), saved: camera,
      } });
      for (const i of order) {
        const [x, y] = matches[i].pixel, spot = at(matches[i].pixel), predicted = projected[i];
        if (predicted && predicted.every((v, k) => v >= 0 && v <= frame[k])) {
          const aim = at(predicted);
          p.path([spot, aim], { stroke: ink(i), width: 1.5 });
          p.circle(...aim, 3, { fill: ink(i), stroke: "#071413" });
        }
        pin(p, spot, i, chosen, { selected: i, basis: frame, holding: grabbed, pairs: ({ dx, dy }) => place(i, [x + dx / scale, y + dy / scale]), saved: camera }, remove(i));
      }
    }).ports({ output: "mark" });
    const controls = canvas(width, 32, p => {
      if (!current) return void p.show(model ? "Drag the model to turn it" : "Send Mark to the projector", 0, 0, width, 32, { color: "quiet" });
      const [x, y] = current.pixel;
      p.show(`${round(x)}  ×  ${round(y)} px`, 0, 1, 130, 30, { fill: "glass", color: ink(chosen), size: 14 });
      for (const [i, [dx, dy]] of [[-1, 0], [1, 0], [0, -1], [0, 1]].entries()) {
        p.show("←→↑↓"[i], 135 + 40 * i, 1, 36, 30, { fill: "key", size: 18, onDrag: { holding: holding(32), basis: frame, pairs: place(chosen, [x + dx, y + dy]), saved: camera } });
      }
      p.show("×", width - 36, 1, 36, 30, { fill: "key", size: 20, onPress: remove(chosen) });
    });
    const rows = 30 * Math.max(2, Math.ceil(matches.length / 4));
    const errors = canvas(width, rows, p => {
      matches.forEach(({ pixel }, i) => {
        const prediction = projected[i], distance = prediction && hypot(...minus(prediction, pixel));
        const x = 90 * (i % 4), y = 30 * Math.floor(i / 4);
        p.rect(x + 1, y, 88, 28, { radius: 4, fill: chosen === i ? "down" : "key", onDrag: { selected: i, holding: holding(rows) } });
        p.circle(x + 14, y + 14, 10, ink(i));
        p.show(i + 1, x + 4, y, 20, 28, { color: "#071413", size: 12 });
        p.show(distance == null ? "—" : distance.toFixed(1) + " px", x + 25, y, 62, 28, { color: excluded === i ? "fault" : distance && distance > 2 ? "hand" : "bright", size: 12 });
      });
    });
    return plate(
      modelPane,
      canvas(width, 22, p => p.show(error ?? fault ?? "Drag a mark to line it up", 0, 0, width, 22, { color: error || fault && matches.length >= 6 ? "fault" : "quiet", size: camera && fault ? 12 : 13 })),
      projector, controls, errors,
      isPicture(size) ? readout(extent(size), { color: "cable" }).ports({ input: "size" }) : field("size"),
    );
  },
});
