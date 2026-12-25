const still = matchMedia("(prefers-reduced-motion: reduce)").matches, $ = (at, from = document) => from.querySelector(at);

const once = $("[data-once]"), again = $(".again");
if (still) once.poster = once.dataset.still;
else { once.preload = "auto"; once.play().catch(() => {}); }
again.hidden = false;
if (still) again.textContent = "Drop them";
again.addEventListener("click", () => { once.currentTime = 0; once.play(); });

const watch = new IntersectionObserver(seen => {
  for (const { target, isIntersecting } of seen) {
    if (isIntersecting && !still) { target.preload = "auto"; target.play().catch(() => {}); } else target.pause();
  }
}, { rootMargin: "120px" });
for (const film of document.querySelectorAll("[data-play]")) { watch.observe(film); if (still) film.controls = true; }

for (const sheet of document.querySelectorAll("[data-loupe]")) {
  const loupe = $(".loupe", sheet), picture = $("img", sheet), size = 330;
  const look = event => {
    const on = picture.getBoundingClientRect(), all = sheet.getBoundingClientRect();
    const x = event.clientX - on.left, y = event.clientY - on.top;
    if (x < 0 || y < 0 || x > on.width || y > on.height) return sheet.classList.remove("close");
    if (!loupe.style.backgroundImage) loupe.style.backgroundImage = `url(${sheet.dataset.loupe}), url(${picture.currentSrc})`;
    const by = Math.max(1.7, 3910 / on.width);
    loupe.style.backgroundSize = `${on.width * by}px auto`;
    loupe.style.backgroundPosition = `${size / 2 - x * by}px ${size / 2 - y * by}px`;
    loupe.style.transform = `translate(${event.clientX - all.left}px, ${event.clientY - all.top}px)`;
    sheet.classList.add("close");
  };
  picture.addEventListener("pointermove", event => { if (event.pointerType === "mouse") look(event); });
  picture.addEventListener("pointerdown", event => { if (!event.button) look(event); });
  sheet.addEventListener("pointerleave", () => sheet.classList.remove("close"));
}
