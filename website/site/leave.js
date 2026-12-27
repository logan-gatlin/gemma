let mouse, pressed;
const away = ({ target, defaultPrevented, button, ctrlKey, metaKey, shiftKey, altKey }) => {
  const link = target.closest?.("a[href]");
  return link && link.origin === location.origin && link.pathname !== location.pathname && !link.target && !defaultPrevented && !button && !ctrlKey && !metaKey && !shiftKey && !altKey ? link : undefined;
};
addEventListener("pointerdown", ({ pointerType }) => { mouse = pointerType === "mouse"; }, { capture: true, passive: true });
addEventListener("mousedown", event => {
  pressed = mouse ? away(event) : undefined;
  if (!pressed) return;
  event.preventDefault();
  location.assign(pressed.href);
});
addEventListener("click", event => { if (pressed && event.detail && away(event) === pressed) event.preventDefault(); });
