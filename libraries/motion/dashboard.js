import { gp, instruments, ui } from "@gemma/core";

const width = 212, height = 150, gauge = 100, total = 129, middle = width / 2, pivot = 88, reach = 64, stop = 1.15;
const round = n => Math.round(n * 100) / 100;
const dial = (angle, radius) => [round(middle + radius * Math.sin(angle)), round(pivot - radius * Math.cos(angle))];
const lean = rate => Math.sign(rate) * stop * Math.min(1, Math.log10(1 + 3 * Math.abs(rate)) / 3.2);

const marks = [1, 10, 100].flatMap(n => [n, -n]);
const major = [0, ...marks].map(n => `M${dial(lean(n), reach - 9)}L${dial(lean(n), reach)}`).join("");
const minor = marks.flatMap(n => [0.2, 0.5, 2, 5].map(part => lean(n * part)))
  .map(angle => `M${dial(angle, reach - 5)}L${dial(angle, reach)}`).join("");
const rim = `M${dial(-stop, reach)}A${reach} ${reach} 0 0 1 ${dial(stop, reach)}`;
const base = `M1 ${pivot + 2}H${middle - 22}Q${middle - 15} ${pivot + 2} ${middle - 13} ${pivot - 4}Q${middle - 8} ${pivot - 13} ${middle} ${pivot - 13}T${middle + 13} ${pivot - 4}Q${middle + 15} ${pivot + 2} ${middle + 22} ${pivot + 2}H${width - 1}V${gauge - 1}H1Z`;

export function dashboard(rate, sum) {
  const { face, ink, mint, travel } = instruments, { linear } = gp;
  const panel = face(width, height, p => {
    const { draw, path, line, text } = p;
    p.opening(0, 0, width, gauge);
    draw.rect(1, 1, width - 2, gauge - 2, { radius: 3, fill: linear("#ece7d2", "#fbf8ea") });
    path(minor, "#59584f", 1);
    path(major + rim, "#59584f", 1.6);
    for (const n of [0, ...marks]) {
      const [x, y] = dial(lean(n), reach + 10 + 6 * Math.abs(Math.sin(lean(n))));
      text(x, y + 4, String(n).replace("-", "−"), ink, 11.5);
    }
    text(width - 16, 82, "/s", ink, 13);
    const angle = travel("needle", rate === null ? -1.45 : lean(rate), 300, rate !== null);
    const [from, to] = [dial(angle, 15), dial(angle, reach - 3)];
    line(from[0], from[1] + 2.5, to[0], to[1] + 2.5, "#0b10132c", 2.8);
    line(...from, ...to, "#c62d18", 2.8);
    draw.path(base, { fill: "#1b2224" });
    p.screw(middle, pivot, 4.8);
    p.lip(0, 0, width, gauge);
    p.well(0, gauge + 8, width, height - gauge - 8);
    p.number(sum, { x: 12, y: total, width: width - 24, size: 25, digits: 9, color: mint });
  });
  return instruments.mount(ui.fixed(width, height, panel), { rate: gauge / 2, reset: total }, { value: total });
}
