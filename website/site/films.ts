const refused = new Set<HTMLVideoElement>();
const mark = (film: HTMLVideoElement, on: boolean) => { refused[on ? "add" : "delete"](film); film.parentElement?.classList.toggle("refused", on); };

export async function play(film: HTMLVideoElement) {
  film.muted = true;
  try { await film.play(); mark(film, false); return true; } catch (error) { if (error instanceof Error && error.name === "NotAllowedError") mark(film, true); return false; }
}
export function rest(film: HTMLVideoElement) { mark(film, false); film.pause(); }

for (const kind of ["touchend", "click", "keydown"]) addEventListener(kind, () => { for (const film of refused) if (film.isConnected) play(film); else refused.delete(film); }, { capture: true, passive: true });
