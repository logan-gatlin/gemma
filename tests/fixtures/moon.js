import { texture } from "@gemma/core";
import { ellipse, picture } from "@gemma/graphics";

const path = { contours: [ellipse({ width: 300, height: 300 })] };

export default {
  name: "Moon",
  outputs: { image: texture() },
  execute() {
    const drawing = { layers: [{ path, fill: [0.9, 0.9, 0.8, 1] }] };
    return { image: picture([drawing], { width: 640, height: 360 }) };
  },
};
