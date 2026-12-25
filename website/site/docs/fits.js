import { Cable } from "./cables.js";
import { ready } from "./gemma.js";
import { call } from "./live.js";
import { still } from "./pane.js";
import { matched, reason, shapes } from "./runs.js";

const known = new Map();
async function shaped(kind) {
  if (!known.has(kind)) known.set(kind, shapes(call, [kind]).then(([found]) => found));
  return known.get(kind);
}

class Pair {
  constructor(root, kinds, svg) {
    Object.assign(this, { root, svg, why: root.querySelector("p"), jacks: [...root.querySelectorAll(".jack")], cable: new Cable(svg) });
    this.picks = [...root.querySelectorAll(".end code")].map((code, i) => {
      const pick = document.createElement("select");
      pick.append(...kinds.map(kind => new Option(kind, kind, false, kind === code.textContent)));
      pick.setAttribute("aria-label", i ? "What the port on the right takes" : "What the port on the left gives");
      pick.addEventListener("change", () => {
        code.textContent = pick.value;
        this.ask();
      });
      code.after(pick);
      return pick;
    });
    root.querySelector(".rope").remove();
    for (const plug of root.querySelectorAll(".plug")) plug.remove();
    this.lay(this.aim());
  }

  aim() {
    const frame = this.svg.getBoundingClientRect(), [from, to] = this.jacks.map(jack => {
      const { left, top, width, height } = jack.getBoundingClientRect();
      return [left + width / 2 - frame.left, top + height / 2 - frame.top];
    });
    return this.root.dataset.fits === "yes" ? [from, to] : [from, [to[0] - Math.min(44, (to[0] - from[0]) * 0.42), to[1] + ((to[0] - from[0]) > 100 ? 25 : 15)]];
  }
  lay(ends) {
    this.ends = ends;
    this.cable.lay(...ends);
  }
  moved() {
    const now = this.aim();
    if (!this.going && JSON.stringify(now) !== JSON.stringify(this.ends)) this.lay(now);
  }
  glide() {
    const from = this.ends, start = performance.now();
    cancelAnimationFrame(this.going);
    const step = now => {
      const share = still.matches ? 1 : Math.min(1, (now - start) / 240), eased = 1 - (1 - share) ** 3, to = this.aim();
      this.lay(from.map((end, i) => end.map((n, way) => n + (to[i][way] - n) * eased)));
      this.going = share < 1 ? requestAnimationFrame(step) : 0;
    };
    this.going = requestAnimationFrame(step);
  }

  async ask() {
    const mine = this.turn = {}, [given, wanted] = this.picks.map(pick => pick.value);
    const answer = await matched(call, await shaped(given), await shaped(wanted));
    if (this.turn !== mine) return;
    this.root.dataset.fits = answer.fits ? "yes" : "no";
    this.why.textContent = reason(answer);
    this.glide();
  }
}

export function fits() {
  const watch = new IntersectionObserver(async seen => {
    for (const { target, isIntersecting } of seen) if (isIntersecting) {
      watch.unobserve(target);
      try { await ready(); } catch { continue; }
      const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
      svg.setAttribute("class", "ropes");
      svg.setAttribute("aria-hidden", "true");
      target.append(svg);
      const pairs = [...target.querySelectorAll(".pair")].map(pair => new Pair(pair, JSON.parse(target.dataset.kinds), svg));
      target.classList.add("live");
      new ResizeObserver(() => { for (const pair of pairs) pair.moved(); }).observe(target);
    }
  }, { rootMargin: "200px 0px" });
  for (const root of document.querySelectorAll(".fits")) watch.observe(root);
}
