import { memory } from "./atlas.js";
import { call } from "./live.js";
import { tried } from "./runs.js";

const plain = said => String(said).split(/\n\s+at /)[0].replace(/^(?:Syntax|Type|Reference|Range)?Error: /, "");

class Mend {
  constructor(root, example) {
    Object.assign(this, { root, example, rows: [...root.querySelectorAll(".tries tbody tr")] });
    this.said = Object.assign(document.createElement("p"), { className: "mended", hidden: true });
    this.said.setAttribute("role", "status");
    root.querySelector(".tries").after(this.said);
    if (memory.held.mended?.includes(this.key)) this.tell("You repaired this node before.");
    this.ask(example.source);
  }
  get key() { return `${document.body.dataset.page} ${this.example.path}`; }
  tell(text) {
    this.said.hidden = !text;
    this.said.textContent = text;
  }

  async ask(source) {
    const mine = this.turn = {}, { example } = this;
    let answers;
    try { answers = await tried(call, example.nodes[0].kind, source, example.tries.map(({ given }) => given)); } catch (error) {
      if (error.refused) return;
      answers = example.tries.map(() => ({ error: error.message }));
    }
    if (this.turn !== mine) return;
    const good = answers.map(({ gave, error }, i) => !error && JSON.stringify(gave) === JSON.stringify(example.tries[i].gave));
    for (const [i, row] of this.rows.entries()) {
      const { gave, error } = answers[i];
      row.classList.toggle("good", good[i]);
      row.querySelector(".lamp").classList.toggle("on", good[i]);
      row.querySelector(".now").textContent = good[i] ? "Right" : error ? plain(error) : `It gives ${gave ? Object.entries(gave).map(([name, value]) => `${name} ${value}`).join(", ") : "null"}`;
    }
    const whole = good.every(Boolean);
    this.root.classList.toggle("whole", whole);
    if (whole) memory.keep({ mended: [...new Set([...memory.held.mended ?? [], this.key])] });
    if (whole || source !== example.source) this.tell(whole ? "It works again. You repaired it." : "");
  }
}

export function mends(byId) {
  const live = new Map(), near = new IntersectionObserver(seen => {
    for (const { target, isIntersecting } of seen) if (isIntersecting && !live.has(target.dataset.for)) live.set(target.dataset.for, new Mend(target, byId.get(target.dataset.for)));
  }, { rootMargin: "300px 0px" });
  for (const root of document.querySelectorAll(".mend")) near.observe(root);
  document.addEventListener("coded", ({ detail: { id, source } }) => live.get(id)?.ask(source));
}
