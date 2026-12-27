(() => {
  const root = document.documentElement, asked = new URLSearchParams(location.search), told = ["touch", "mouse"].find(hand => asked.has(hand));
  root.dataset.hand = told ?? (matchMedia("(hover: none), (pointer: coarse)").matches ? "touch" : "mouse");
  root.dataset.device = root.dataset.hand === "touch" ? "phone" : "computer";
  if (!told) window.addEventListener("pointerdown", ({ pointerType }) => { root.dataset.hand = pointerType === "mouse" ? "mouse" : "touch"; }, true);
})();
