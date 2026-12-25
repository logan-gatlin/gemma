import { input, instruments, number, output, transform, transforms, ui } from "@gemma/core";

const { from, join } = transforms;

export default {
  name: "Orbit",
  description: "The place of a moon that goes around a planet that goes around a sun",
  accent: "#8cc8ff",
  inputs: { day: input(number(), 0, "How many days have passed.") },
  outputs: {
    planet: output(transform(3), "Where the planet is."),
    moon: output(transform(3), "Where the moon is."),
  },
  execute({ inputs: { day } }) {
    if (day === null) return null;
    const around = from({ rotation: [0, day, 0] });
    const planet = join(around, from({ position: [300, 0, 0], scale: 0.4 }));
    const month = from({ rotation: [0, 13 * day, 0] });
    const moon = join(join(planet, month), from({ position: [200, 0, 0], scale: 0.3 }));
    return { planet, moon };
  },
  display({ output }) {
    const places = [["#6db8ff", output("planet")], ["#d8dde0", output("moon")]];
    const sky = instruments.screen(140, ({ draw, width, height }) => {
      const center = [width / 2, height / 2], small = 0.17;
      draw.circle(...center, 9, { fill: "#ffd76a" });
      for (const [fill, place] of places) if (place) {
        const [x, , z] = place.origin;
        draw.circle(center[0] + small * x, center[1] + small * z, 5, { fill });
      }
    });
    return [
      instruments.mount(sky, {}, { planet: 45, moon: 100 }),
      ui.number("day", { step: 1 }),
    ];
  },
};
