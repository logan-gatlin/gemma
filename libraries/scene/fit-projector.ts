import type { Place } from "./places.ts";
import { all, type Pull, type Handler, type Vector2, type Mesh, type Kind, type Vector3, type Points, type Range, type Step, type Picture } from "@gemma/core";
import { nodeError, clamp, exporting, grid, memo, vectors } from "@gemma/core/internal.ts";
import { compute, isPicture } from "@gemma/graphics/pass.ts";
import { extent, pixels, type Dimensions } from "@gemma/graphics/size.ts";
import { canvas, field, plate, readout, type Pen } from "@gemma/ui";
import { fitProjector, type Match } from "./calibration.ts";
import { modelView, picker, room } from "./landmarks.ts";
import { spun, home } from "./orbit.ts";
import { mount } from "./panels.ts";
import { type Thing, type Lines } from "./shapes.ts";
import { optics, project, viewOf, type Camera } from "./view.ts";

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

function pin(p: Pen, [x, y]: Vector2, i: number, selected: number, onDrag: Handler, onRightPress: Handler) {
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

const calibration = memo((pairs: readonly Match[]) => {
  let key: string, result: ReturnType<typeof solve>;
  function solve(basis: Vector2, frame: Vector2) {
    const matches = resized(pairs, basis, frame);
    const changed = matches.length && frame[0] * basis[1] !== frame[1] * basis[0];
    const fit = changed ? { camera: null, fault: "Picture shape changed. Check the marks" } : fitProjector(matches, frame);
    return { matches, ...fit };
  }
  return (basis: Vector2, frame: Vector2) => {
    const next = `${basis}/${frame}`;
    if (key !== next) {
      result = solve(basis, frame);
      key = next;
    }
    return result;
  };
});

type Row = {
  /** The mesh or objects to turn and pick points on with the mouse. */
  model?: readonly (Thing | Mesh<{ position: Kind<Vector3>; normal: Kind<Vector3> }> | Lines | null)[] | Points<Place> | null;
  /** The projector resolution, or a picture of the same size to line the marks up with. */
  size: Dimensions | Picture | null;
};

type Result = {
  /** The last camera fitted to at least six points, for Render. */
  camera: Camera | null;
  /** Show a crosshair on the projector while holding or nudging a mark. */
  mark: Picture | null;
};

export default class FitProjector {
  static meta = {
    name: "Fit Projector",
    description: "Pick landmarks on a model and drag the matching marks in the projector picture to fit a camera",
    tags: ["projection mapping", "calibration", "align", "3D", "camera", "perspective", "lens shift", "landmarks"],
    accent: "#8fd0c0",
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round">
      <path d="M2 4l5-2 5 2-5 2zM2 4v6l5 2V6m5-2v3"/><circle cx="12" cy="12" r="3.2"/><path d="M12 6.5v3M12 14.5v3M6.5 12h3m5 0h3"/>
    </svg>`,
  };
  view = home;
  selected: Range<0> & Step<1> = 0;
  holding = false;
  pairs: readonly Match[] = [];
  basis = optics.frame;
  size: Dimensions | Picture = optics.frame;
  saved: Camera | null = null;
  private previous?: { frame: Vector2; camera: Camera | null }[];

  execute(rows: readonly Row[]): Result[] {
    const { basis, saved, selected, holding } = this, fitAt = calibration(this.pairs), active = holding && !exporting();
    const previous: NonNullable<FitProjector["previous"]> = [];
    const results = rows.map(({ size }, i) => {
      const before = this.previous?.[i], frame = pixels(size) ?? before?.frame ?? basis;
      const fit = fitAt(basis, frame), prior = saved ?? before?.camera;
      const keep = prior && prior.frame[0] * frame[1] === prior.frame[1] * frame[0];
      const camera = fit.camera ?? (keep ? { ...prior, frame } : null);
      const chosen = fit.matches[selectedOf(selected, fit.matches)];
      previous.push({ camera, frame });
      return { camera, mark: active && chosen ? target(frame, chosen) : null };
    });
    this.previous = previous;
    return results;
  }

  display({ model: given, size }: Row) {
    const { pairs, basis } = this;
    const { outputs, index } = all<FitProjector>(), camera = outputs[index]?.camera ?? null;
    const frame = pixels(size) ?? this.previous?.[index]?.frame ?? basis;
    const fit = calibration(pairs)(basis, frame), { matches, excluded } = fit;
    const error = nodeError(), fault = camera && !fit.camera ? `Last camera · ${fit.fault}` : fit.fault;
    const chosen = selectedOf(this.selected, matches), current = matches[chosen];
    const fitted = camera && viewOf(camera), model = modelView(given, this.view), surface = model && picker(model);
    const projected = matches.map(({ point }) => fitted && project(fitted, point).position);
    const edit = (i: number, pairs: readonly Match[]) => {
      this.selected = i;
      return { basis: frame, pairs, saved: camera };
    };
    const remove = (i: number) => () => edit(Math.max(0, min(i, matches.length - 2)), matches.toSpliced(i, 1));
    const hold = (i: number, held: (pull: Pull) => boolean, move?: (pull: Pull) => readonly Match[]): Handler => pull => {
      this.selected = i;
      this.holding = held(pull);
      if (move) return edit(i, move(pull));
    };
    const place = (i: number, pixel: Vector2) => matches.with(i, { point: matches[i].point, pixel: within(pixel, frame) });
    const order = matches.map((_, i) => i).filter(i => i !== chosen);
    if (current) order.push(chosen);
    const modelPane = canvas(width, height, p => {
      p.rect(0, 0, width, height, "glass");
      if (!model) return void p.show(current ? "Model missing. Your points are saved" : "Connect a model to pick points", 0, 0, width, height, { color: "quiet" });
      p.show(model.image, 0, 0, width, height);
      if (!surface) return;
      const click = ({ dx, dy }: Pull) => hypot(dx, dy) < 3;
      const view = this.view, turn = spun(view);
      p.rect(0, 0, width, height, { cursor: "crosshair", onDrag: pull => {
        this.view = click(pull) ? view : turn(pull);
        if (pull.held || !click(pull)) return;
        const { x, y } = pull.from, point = surface.pick([x, y]);
        if (!point) return;
        const at = fitted && project(fitted, point);
        const [u, v] = project(model.camera, point).position;
        const pixel = at?.state === "visible" ? at.position : within([u / width * frame[0], v / height * frame[1]], frame);
        return edit(matches.length, [...matches, { point, pixel }]);
      } });
      for (const i of order) {
        const at = surface.visible(matches[i].point);
        if (at) pin(p, at, i, chosen, hold(i, grabbed), remove(i));
      }
    }).ports({ input: "model", output: "camera" });
    const projector = canvas(width, height, p => {
      const { left, top, w, h, scale, at, from } = mount({ frame }, room);
      p.rect(0, 0, width, height, "glass");
      if (isPicture(size)) p.show(size, left, top, w, h);
      else grid(p, left, top, left + w, top + h, 8, 6);
      p.rect(left, top, w, h, { stroke: "bright", width: 1, cursor: "crosshair", onDrag: current && hold(chosen, grabbed,
        ({ from: origin, dx, dy }) => place(chosen, from([origin.x + dx, origin.y + dy]))) });
      for (const i of order) {
        const [x, y] = matches[i].pixel, spot = at(matches[i].pixel), predicted = projected[i];
        if (predicted && predicted.every((v, k) => v >= 0 && v <= frame[k])) {
          const aim = at(predicted);
          p.path([spot, aim], { stroke: ink(i), width: 1.5 });
          p.circle(...aim, 3, { fill: ink(i), stroke: "#071413" });
        }
        pin(p, spot, i, chosen, hold(i, grabbed, ({ dx, dy }) => place(i, [x + dx / scale, y + dy / scale])), remove(i));
      }
    }).ports({ output: "mark" });
    const controls = canvas(width, 32, p => {
      if (!current) return void p.show(model ? "Drag the model to turn it" : "Send Mark to the projector", 0, 0, width, 32, { color: "quiet" });
      const [x, y] = current.pixel;
      p.show(`${round(x)}  ×  ${round(y)} px`, 0, 1, 130, 30, { fill: "glass", color: ink(chosen), size: 14 });
      for (const [i, [dx, dy]] of [[-1, 0], [1, 0], [0, -1], [0, 1]].entries()) {
        p.show("←→↑↓"[i], 135 + 40 * i, 1, 36, 30, { fill: "key", size: 18, onDrag: hold(chosen, holding(32), () => place(chosen, [x + dx, y + dy])) });
      }
      p.show("×", width - 36, 1, 36, 30, { fill: "key", size: 20, onPress: remove(chosen) });
    });
    const rows = 30 * Math.max(2, Math.ceil(matches.length / 4));
    const errors = canvas(width, rows, p => {
      matches.forEach(({ pixel }, i) => {
        const prediction = projected[i], distance = prediction && hypot(...minus(prediction, pixel));
        const x = 90 * (i % 4), y = 30 * Math.floor(i / 4);
        p.rect(x + 1, y, 88, 28, { radius: 4, fill: chosen === i ? "down" : "key", onDrag: hold(i, holding(rows)) });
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
  }
}
