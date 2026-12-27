(() => {
  const root = document.documentElement, narrow = matchMedia("(max-width: 819px)"), entry = performance.getEntriesByType("navigation")[0], type = entry && "type" in entry && entry.type;
  const kept = <T>(read: () => T) => { try { return read(); } catch { return null; } };
  const fold = () => { root.dataset.contents = kept(() => localStorage.getItem("gemma-contents")) ?? (narrow.matches ? "folded" : "open"); };
  fold();
  narrow.addEventListener("change", fold);
  history.scrollRestoration = "manual";

  const place: { id: string; by: number } | null = type === "navigate" ? null : type === "reload" && kept(() => JSON.parse(sessionStorage.getItem("gemma-docs-place")!)) || history.state;
  const id = place?.id ?? decodeURIComponent(location.hash.slice(1));
  if (!id) return;
  let moved = false, one: HTMLElement | null, held: number;
  const put = () => {
    if (one && moved) return;
    one = document.getElementById(id);
    if (one) {
      one.scrollIntoView({ behavior: "instant" });
      if (place) scrollBy({ top: one.getBoundingClientRect().top + place.by, behavior: "instant" });
      held = one.getBoundingClientRect().top;
    }
    root.classList.remove("returning");
  };
  const hold = () => {
    const off = one ? one.getBoundingClientRect().top - held : 0;
    if (Math.abs(off) > (moved ? innerHeight : 1)) scrollBy({ top: off, behavior: "instant" });
    else if (moved) held += off;
  };
  const free = () => removeEventListener("scroll", hold);
  const seek = () => {
    if (document.readyState !== "loading" || document.getElementById(id)?.closest(".paper > *")!.nextElementSibling) put();
    else requestAnimationFrame(seek);
  };
  root.classList.add("returning");
  seek();
  for (const kind of ["wheel", "touchstart", "pointerdown", "keydown"]) addEventListener(kind, () => { moved = true; }, { once: true, passive: true });
  addEventListener("load", put, { once: true });
  addEventListener("scroll", hold, { passive: true });
  for (const kind of ["settled", "pointerdown", "keydown"]) addEventListener(kind, free, { once: true, passive: true });
})();
