import type { Lead } from "./engine/view.js";
import { make, plug } from "./card.js";
import { ask } from "./gemma.js";

const SVG = "http://www.w3.org/2000/svg";
export const lead = (given: Lead) => ask("lead", given);

export class Cable {
  declare g: SVGGElement;
  declare paths: SVGPathElement[];
  declare tips?: (SVGGElement & { $turn?: string })[];
  declare angle: number;
  declare at?: string;
  constructor(svg: Element) {
    this.g = document.createElementNS(SVG, "g");
    this.g.setAttribute("class", "cable");
    this.paths = [];
    svg.append(this.g);
  }
  lay(from: number[], to: number[], { plugs = [true, true], ...more }: Partial<Lead> & { plugs?: boolean[] } = {}) {
    const drawn = lead({ from, to, ...more });
    if (!drawn) return false;
    const { coats, outlet, plug: end } = drawn;
    this.angle = end;
    while (this.paths.length < coats.length) {
      const path = document.createElementNS(SVG, "path");
      this.g.append(path);
      this.paths.push(path);
    }
    for (const [i, { d, color, opacity }] of coats.entries()) {
      this.paths[i].setAttribute("d", d);
      this.paths[i].setAttribute("fill", color);
      this.paths[i].setAttribute("opacity", String(opacity));
    }
    for (const [i, [at, angle, input]] of ([[from, outlet, false], [to, end, true]] as const).entries()) if (plugs[i]) {
      this.tips ??= [];
      this.tips[i] ??= this.g.appendChild(document.createElementNS(SVG, "g"));
      const tip = this.tips[i];
      tip.setAttribute("transform", `translate(${at[0] - 50} ${at[1] - 50})`);
      const turn = angle.toFixed(2);
      if (tip.$turn !== turn) {
        tip.$turn = turn;
        const drawn = make(plug(input, [angle]));
        for (const [key, value] of [["width", 100], ["height", 100]] as const) drawn.setAttribute(key, String(value));
        tip.replaceChildren(drawn);
      }
    }
    return true;
  }
  remove() { this.g.remove(); }
}
