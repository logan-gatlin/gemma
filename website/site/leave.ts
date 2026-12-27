let mouse: boolean, pressed: HTMLAnchorElement | undefined;
const away = ({ target, defaultPrevented, button, ctrlKey, metaKey, shiftKey, altKey }: MouseEvent) => {
  const link = target instanceof Element && target.closest<HTMLAnchorElement>("a[href]");
  return link && link.origin === location.origin && link.pathname !== location.pathname && !link.target && !defaultPrevented && !button && !ctrlKey && !metaKey && !shiftKey && !altKey ? link : undefined;
};
window.addEventListener("pointerdown", ({ pointerType }) => { mouse = pointerType === "mouse"; }, { capture: true, passive: true });
window.addEventListener("mousedown", event => {
  pressed = mouse ? away(event) : undefined;
  if (!pressed) return;
  event.preventDefault();
  location.assign(pressed.href);
});
window.addEventListener("click", event => { if (pressed && event.detail && away(event) === pressed) event.preventDefault(); });
