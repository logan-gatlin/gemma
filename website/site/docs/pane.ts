import { el, make, patch, type Tag } from "./card.js";
import { code, type Style } from "./code.js";

export const narrow = matchMedia("(max-width: 860px), (pointer: coarse)");
export const thumb = matchMedia("(pointer: coarse)");
export const slim = matchMedia("(max-width: 700px)");
export const still = matchMedia("(prefers-reduced-motion: reduce)");
const LINE = 21, TOP = 10;

export function tool(tabs: Element, text: string, act: (event: MouseEvent) => void) {
  const button = document.createElement("button");
  Object.assign(button, { type: "button", textContent: text });
  button.addEventListener("click", act);
  tabs.append(button);
  return button;
}

export function saved(name: string, blob: Blob) {
  const link = document.createElement("a"), href = URL.createObjectURL(blob);
  Object.assign(link, { href, download: name }).click();
  setTimeout(() => URL.revokeObjectURL(href), 1000);
}

export class Pane {
  declare tabs: HTMLElement;
  declare scroller: HTMLElement;
  declare text: HTMLElement;
  declare undo: HTMLButtonElement;
  declare fold: HTMLButtonElement;
  declare edit: HTMLButtonElement;
  declare pad: HTMLTextAreaElement;
  declare glass: HTMLElement;
  declare typed: (source: string) => void;
  declare stuck?: boolean;
  declare source: string;
  declare tree?: Tag;
  constructor(glass: HTMLElement, typed: (source: string) => void, back: () => void) {
    Object.assign(this, { glass, typed });
    this.tabs = glass.querySelector<HTMLElement>(".tabs")!;
    this.undo = tool(this.tabs, "Undo my changes", back);
    this.undo.hidden = true;
    const copy = tool(this.tabs, "Copy", async () => {
      const done = await navigator.clipboard?.writeText(this.source).then(() => true, () => false);
      copy.textContent = done ? "Copied" : "Not allowed here";
      setTimeout(() => copy.textContent = "Copy", 1400);
    });
    const page = glass.querySelector<HTMLElement>(".code")!, box = document.createElement("div");
    box.className = "code";
    page.className = "";
    page.replaceWith(box);
    box.append(page);
    [this.scroller, this.text] = [box, page.querySelector("code")!];
    const foot = document.createElement("div");
    foot.className = "foot";
    box.after(foot);
    this.fold = tool(foot, "", () => this.folded(!box.classList.contains("folded")));
    this.fold.hidden = true;
    this.folded(narrow.matches);
    narrow.addEventListener("change", () => this.folded(narrow.matches));
    this.pad = document.createElement("textarea");
    Object.assign(this.pad, { spellcheck: false, autocapitalize: "off", autocomplete: "off", wrap: "off" });
    this.pad.setAttribute("aria-label", "Code of the example");
    this.pad.setAttribute("autocorrect", "off");
    box.append(this.pad);
    this.edit = tool(this.tabs, "Edit", () => this.writing(!glass.classList.contains("writing")));
    this.edit.className = "edit";
    copy.before(this.edit);
    this.pad.addEventListener("input", () => typed(this.pad.value));
    this.pad.addEventListener("keydown", event => {
      event.stopPropagation();
      if (event.key === "Escape") this.pad.blur();
      if (event.key !== "Tab" || event.shiftKey) return;
      event.preventDefault();
      this.pad.setRangeText("  ", this.pad.selectionStart, this.pad.selectionEnd, "end");
      typed(this.pad.value);
    });
  }

  locked() {
    this.stuck = this.pad.readOnly = this.edit.hidden = true;
  }
  writing(on: boolean) {
    this.glass.classList.toggle("writing", on);
    this.edit.textContent = on ? "Done" : "Edit";
    if (on) this.pad.focus({ preventScroll: true }); else this.pad.blur();
  }
  folded(on: boolean) {
    this.scroller.classList.toggle("folded", on);
    this.counted();
  }
  counted() {
    const count = this.text.childElementCount;
    this.fold.hidden = !narrow.matches || count < 17;
    this.fold.textContent = this.scroller.classList.contains("folded") ? `All ${count} lines` : "Fewer lines";
  }

  get rows() { return this.text.querySelectorAll<HTMLElement>(".line"); }

  write(source: string, { title, fresh, faults, changed, language, locked = false }: Style & { title?: string; changed?: boolean; locked?: boolean }) {
    this.source = source;
    if (title) this.tabs.querySelector("b")!.textContent = title;
    if (this.pad.value !== source) this.pad.value = source;
    this.pad.cols = 2 + Math.max(...source.split("\n").map(line => line.length));
    this.pad.readOnly = locked || !!this.stuck;
    this.edit.hidden = !thumb.matches || this.pad.readOnly;
    const tree = el("code", null, code(source, { fresh, faults, language }));
    if (this.tree) patch(this.text, this.tree, tree);
    else this.text.replaceChildren(...tree.children.map(make));
    this.tree = tree;
    this.undo.hidden = !changed;
    this.counted();
  }

  light(lines: Set<number>) {
    for (const [i, row] of this.rows.entries()) row.toggleAttribute("data-lit", lines.has(i + 1));
  }

  seen(from: number, to: number, smooth = true) {
    const { scroller } = this, top = TOP + (from - 1) * LINE, bottom = TOP + to * LINE;
    if (top >= scroller.scrollTop && bottom <= scroller.scrollTop + scroller.clientHeight) return;
    const at = bottom - top > scroller.clientHeight - 40 ? top - 20 : (top + bottom - scroller.clientHeight) / 2;
    scroller.scrollTo({ top: at, behavior: smooth && !still.matches ? "smooth" : "instant" });
  }

  spot(event: MouseEvent) {
    const line = Math.floor((event.clientY - this.text.getBoundingClientRect().top) / LINE) + 1, row = this.text.children[line - 1];
    const word = row && [...row.querySelectorAll<HTMLElement>("[data-word]")].find(token => { const box = token.getBoundingClientRect(); return event.clientX >= box.left && event.clientX <= box.right; })?.dataset.word;
    return { line: row ? line : undefined, word };
  }
}
