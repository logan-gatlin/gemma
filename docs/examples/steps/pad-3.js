import { gp, input, instruments, ui, vector } from "@gemma/core";

const size = 160, view = gp.view({ width: size, height: size }, 68);

function pad(place) {
  return instruments.face(size, size, p => {
    p.well(0, 0, size, size);
    p.graticule(...view.at([-1, 1]), ...view.at([1, -1]), 4, 4);
    if (!place) return p.note("—");
    p.bead(...view.at(place), 9, false, instruments.amber);
  });
}

export default {
  name: "Pad",
  inputs: { place: input(vector(2), [0, 0]) },
  outputs: { place: vector(2) },
  execute: ({ inputs }) => ({ place: inputs.place }),
  actions: {
    pull({ start, dx, dy, moved }) {
      const [x, y] = start.place, share = 1 / view.scale, limits = { min: -1, max: 1, stops: [0] };
      return { place: [moved(x, dx, share, limits), moved(y, -dy, share, limits)] };
    },
  },
  display({ ports }) {
    const drawing = pad(ports.place.value).onDrag(ui.action("pull"));
    return [ui.ports(ui.fixed(size, size, drawing), { input: "place", output: "place" })];
  },
};
