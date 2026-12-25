export const still = matchMedia("(prefers-reduced-motion: reduce)").matches || navigator.connection?.saveData === true;
const refused = new Set();
const mark = (film, on) => { refused[on ? "add" : "delete"](film); film.parentElement?.classList.toggle("refused", on); };

export async function play(film) {
  film.muted = true;
  try { await film.play(); mark(film, false); return true; } catch ({ name }) { if (name === "NotAllowedError") mark(film, true); return false; }
}
export function rest(film) { mark(film, false); film.pause(); }

for (const kind of ["touchend", "click", "keydown"]) addEventListener(kind, () => { for (const film of refused) if (film.isConnected) play(film); else refused.delete(film); }, { capture: true, passive: true });
