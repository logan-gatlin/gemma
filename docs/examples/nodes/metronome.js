import { gp, input, instruments, number, output, ui } from "@gemma/core";

const width = 212, height = 132, foot = [106, 110], long = 92;

const swing = turns => 26 * Math.sin(Math.PI * turns);
const place = (angle, reach) => {
  const turn = (angle * Math.PI) / 180;
  return [foot[0] + reach * Math.sin(turn), foot[1] - reach * Math.cos(turn)];
};

function box(angle, pace) {
  return instruments.face(width, height, ({ draw, rod, disc, screw, opening, cast }) => {
    const body = "M40 4H172L188 126Q188 130 184 130H28Q24 130 24 126Z";
    draw.path(body, { fill: "#7a4a2b", stroke: "#4d2c18", strokeWidth: 1.5 });
    opening(46, 12, 120, 98, { radius: 6 });
    for (const [x, y] of [[36, 122], [176, 122]]) screw(x, y);
    const tip = place(angle, long), weight = place(angle, 80 - pace / 4);
    rod(...foot, ...tip, 4);
    disc(...weight, 11, "brass");
    const fill = gp.linear("#a56b41", "#7a4a2b");
    draw.rect(34, 104, 144, 10, { radius: 2, fill, shadow: cast(1) });
  });
}

export default {
  name: "Metronome",
  description: "Count the beats of a rhythm",
  accent: "#d9a656",
  inputs: { pace: input(number({ unit: "/min" }), 90, "How many beats a minute.") },
  outputs: { beat: output(number(), "The number of the beat, counted from 0.") },
  execute({ inputs: { pace } }) {
    if (pace === null) return null;
    return { beat: Math.floor((performance.now() / 1000 / 60) * pace) };
  },
  display({ ports }) {
    const pace = ports.pace.value, turns = (performance.now() / 1000 / 60) * (pace ?? 0);
    return [
      ui.ports(ui.fixed(width, height, box(swing(turns), pace ?? 0)), { output: "beat" }),
      ui.number("pace", { min: 0, max: 240, step: 1 }),
    ];
  },
};
