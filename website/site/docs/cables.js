import { make, plug } from "./card.js";

let exports;
const encoder = new TextEncoder(), decoder = new TextDecoder(), SVG = "http://www.w3.org/2000/svg";
const stand = () => { throw new Error("This engine only draws cables."); };

let coming;
export const ready = () => coming ??= (async () => {
  const imports = { page: Object.fromEntries(["open", "close", "exchange", "parts", "size", "take", "width"].map(name => [name, stand])) }, load = () => fetch(new URL("../engine/gemma.wasm", import.meta.url));
  let made;
  try { made = await WebAssembly.instantiateStreaming(load(), imports); } catch { made = await WebAssembly.instantiate(await (await load()).arrayBuffer(), imports); }
  ({ instance: { exports } } = made);
})();

export function lead(given) {
  if (!exports) return null;
  const line = encoder.encode(JSON.stringify(["lead", given])), place = exports.room(line.length);
  new Uint8Array(exports.memory.buffer, place, line.length).set(line);
  const answer = exports.ask(place, line.length), [good, value] = JSON.parse(decoder.decode(new Uint8Array(exports.memory.buffer, answer, exports.answered())));
  return good ? value : null;
}

export class Cable {
  constructor(svg) {
    this.g = document.createElementNS(SVG, "g");
    this.g.setAttribute("class", "cable");
    this.paths = [];
    svg.append(this.g);
  }
  lay(from, to, { plugs = [true, true], ...more } = {}) {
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
      this.paths[i].setAttribute("opacity", opacity);
    }
    for (const [i, [at, angle, input]] of [[from, outlet, false], [to, end, true]].entries()) if (plugs[i]) {
      const tip = (this.tips ??= [])[i] ??= this.g.appendChild(document.createElementNS(SVG, "g"));
      tip.setAttribute("transform", `translate(${at[0] - 50} ${at[1] - 50})`);
      const turn = angle.toFixed(2);
      if (tip.$turn !== turn) {
        tip.$turn = turn;
        const drawn = make(plug(input, [angle]));
        for (const [key, value] of [["width", 100], ["height", 100]]) drawn.setAttribute(key, value);
        tip.replaceChildren(drawn);
      }
    }
    return true;
  }
  remove() { this.g.remove(); }
}
