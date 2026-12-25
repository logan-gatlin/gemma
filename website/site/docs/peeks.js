import { known, names } from "./pane.js";

const pages = new Map(), touch = matchMedia("(hover: none)");
const heads = "h1, h2, h3, h4", level = node => +node.tagName[1];

function fetched(path) {
  if (!pages.has(path)) pages.set(path, fetch(path).then(answer => answer.ok ? answer.text() : "", () => "").then(text => new DOMParser().parseFromString(text, "text/html")));
  return pages.get(path);
}

export async function excerpt(to, most = 3) {
  const { pathname, hash } = new URL(to, location), page = pathname === location.pathname ? document : await fetched(pathname), made = document.createDocumentFragment();
  const start = hash ? page.getElementById(decodeURIComponent(hash.slice(1))) : page.querySelector("h1");
  if (!start) return made;
  if (start.matches("tr")) {
    const title = document.createElement("h3"), said = document.createElement("p"), [name, ...rest] = start.cells;
    title.textContent = name.textContent;
    said.append(...rest.slice(0, 1).flatMap(cell => [...document.importNode(cell, true).childNodes]));
    made.append(title, said);
    return made;
  }
  const title = document.createElement("h3");
  title.textContent = start.textContent;
  made.append(title);
  let at = start.nextElementSibling, count = 0;
  for (; at && count < most && !(at.matches(heads) && level(at) <= level(start)); at = at.nextElementSibling) {
    if (!at.matches("p, ul, ol, blockquote, .scroll, pre.print:not(.news), h3, h4") || at.matches(".before, .wrong")) continue;
    const copy = document.importNode(at, true);
    copy.removeAttribute("id");
    for (const one of copy.querySelectorAll("[id]")) one.removeAttribute("id");
    for (const one of copy.querySelectorAll(".wired, .lit")) one.classList.remove("wired", "lit");
    made.append(copy);
    count += !at.matches("h3, h4");
  }
  return made;
}

let note, from, coming, going;
function away() {
  clearTimeout(coming);
  clearTimeout(going);
  note?.remove();
  from?.removeAttribute("aria-describedby");
  note = from = undefined;
}

async function show(link) {
  await names;
  const { name } = link.dataset, told = known[name], made = document.createElement("div");
  Object.assign(made, { className: "peek", id: "peek" });
  made.setAttribute("role", "note");
  if (told) {
    const title = document.createElement("h3"), said = document.createElement("p"), on = document.createElement("p"), more = document.createElement("a");
    [title.className, title.textContent] = ["sign", told.sign];
    said.textContent = told.said;
    on.className = "on";
    Object.assign(more, { href: told.to, textContent: told.on });
    on.append(more);
    made.append(title, said, on);
  } else made.append(await excerpt(link.getAttribute("href"), 2));
  if (from !== link || made.childElementCount < 1) return;
  note?.remove();
  note = made;
  document.body.append(note);
  link.setAttribute("aria-describedby", "peek");
  if (touch.matches) {
    note.classList.add("low");
    const { bottom } = link.getBoundingClientRect(), over = bottom + 16 - (innerHeight - note.offsetHeight);
    if (over > 0) scrollBy({ top: over, behavior: "smooth" });
  } else {
    const box = link.getClientRects()[0], { offsetWidth: wide, offsetHeight: high } = note, below = box.bottom + 10 + high < innerHeight - 8 || box.top < high + 60;
    note.style.left = Math.max(10, Math.min(innerWidth - wide - 10, box.left - 18)) + "px";
    note.style.top = (below ? box.bottom + 10 : box.top - high - 10) + "px";
  }
  note.addEventListener("pointerenter", () => clearTimeout(going));
  note.addEventListener("pointerleave", leave);
}
function leave() {
  clearTimeout(coming);
  going = setTimeout(away, 180);
}

const peeky = "a.name[data-name], a[data-peek]";
export function peeks() {
  document.addEventListener("pointerover", ({ target, pointerType }) => {
    const link = pointerType !== "touch" && target.closest?.(peeky);
    if (!link || link.closest(".peek")) return;
    clearTimeout(going);
    if (link === from) return;
    clearTimeout(coming);
    coming = setTimeout(() => {
      away();
      from = link;
      show(link);
    }, 420);
  });
  document.addEventListener("pointerout", ({ target }) => { if (target.closest?.(peeky)) leave(); });
  document.addEventListener("focusin", ({ target }) => {
    if (!target.matches(peeky) || !target.matches(":focus-visible") || target.closest(".peek")) return;
    away();
    from = target;
    show(target);
  });
  document.addEventListener("focusout", ({ target }) => { if (target === from) leave(); });
  document.addEventListener("click", event => {
    const link = event.target.closest("a.name[data-name]");
    if (event.defaultPrevented) return away();
    if (touch.matches && link && !link.closest(".peek") && link !== from) {
      event.preventDefault();
      away();
      from = link;
      return show(link);
    }
    if (!event.target.closest(".peek")) away();
  });
  addEventListener("keydown", ({ key }) => { if (key === "Escape") away(); });
  addEventListener("scroll", () => { if (!touch.matches) away(); }, { passive: true });
}
