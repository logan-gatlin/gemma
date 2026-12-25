import { play, rest, still } from "./films.js";
import { visit } from "./way.js";

const $ = (at, from = document) => from.querySelector(at), root = document.documentElement, small = matchMedia("(max-width: 860px)");

const once = $("[data-once]"), again = $(".again");
const waits = () => { once.poster = once.dataset.still; again.textContent = "Drop them"; };
if (still) waits(); else { once.preload = "auto"; play(once).then(done => { if (!done && once.paused) waits(); }); }
once.addEventListener("playing", () => { again.textContent = "Drop them again"; });
again.hidden = false;
again.addEventListener("click", () => { once.currentTime = 0; play(once); });

const watch = new IntersectionObserver(seen => {
  for (const { target, isIntersecting } of seen) {
    if (isIntersecting && !still) { target.preload = "auto"; play(target); } else rest(target);
  }
}, { rootMargin: "120px" });
for (const film of document.querySelectorAll("[data-play]")) { watch.observe(film); if (still) film.controls = true; }

for (const near of document.querySelectorAll(".near")) {
  let moved = false;
  near.addEventListener("pointerdown", () => { moved = true; }, { passive: true });
  near.addEventListener("wheel", () => { moved = true; }, { passive: true });
  new ResizeObserver(() => { if (!moved) near.scrollLeft = near.dataset.from * near.scrollWidth; }).observe(near);
}

for (const sheet of document.querySelectorAll("[data-loupe]")) {
  const loupe = $(".loupe", sheet), picture = $("img", sheet), size = 330;
  const look = ({ clientX, clientY }) => {
    const on = picture.getBoundingClientRect(), x = clientX - on.left, y = clientY - on.top;
    if (!loupe.style.backgroundImage) loupe.style.backgroundImage = `url(${sheet.dataset.loupe}), url(${picture.currentSrc})`;
    const by = Math.max(1.7, 3910 / on.width);
    loupe.style.backgroundSize = `${on.width * by}px auto`;
    loupe.style.backgroundPosition = `${size / 2 - x * by}px ${size / 2 - y * by}px`;
    loupe.style.transform = `translate(${x}px, ${y}px)`;
    sheet.classList.add("close");
  };
  const away = () => sheet.classList.remove("close");
  picture.addEventListener("pointermove", event => { if (event.pointerType === "mouse" && root.dataset.hand === "mouse" && !small.matches) look(event); else away(); });
  sheet.addEventListener("pointerleave", away);
  sheet.addEventListener("click", away);
}

document.addEventListener("click", event => {
  const path = event.target.closest("a[href^='#']")?.hash.slice(1), to = path && document.getElementById(path);
  if (!to || event.defaultPrevented || event.ctrlKey || event.metaKey || event.shiftKey) return;
  event.preventDefault();
  visit(path);
  to.scrollIntoView({ behavior: still ? "instant" : "smooth" });
  to.tabIndex = -1; to.focus({ preventScroll: true });
});

const code = $(".code"), more = $(".more", code);
code.classList.add("short");
more.addEventListener("click", () => { code.classList.remove("short"); $("pre", code).focus({ preventScroll: true }); });
