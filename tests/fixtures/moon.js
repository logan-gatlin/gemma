import { ellipse, paint } from "@gemma/graphics";

const path = ellipse({ width: 300, height: 300 });

export default class {
  static meta = { name: "Moon" };
  static test = 'out image:texture';
  execute() {
    const drawing = { layers: [{ path, fill: [0.9, 0.9, 0.8, 1] }] };
    return [{ image: paint([drawing], { width: 640, height: 360 }) }];
  }
}
