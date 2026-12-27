type Watch = (scene: HTMLElement, own: DOMRect, size: readonly number[]) => readonly unknown[] | null;

export function unpack(control: string, value: unknown) {
  if (control.startsWith("page:") && Array.isArray(value)) {
    if (control === "page:Area") {
      const [width, height, x, y, windowWidth, windowHeight, density] = value;
      return { width, height, x, y, windowWidth, windowHeight, density };
    } else if (control === "page:Scroll") {
      const [at, end, windowHeight, sectionTop, sectionHeight, top, height, stick, stickHeight] = value;
      return { at, end, windowHeight, sectionTop, sectionHeight, top, height, stick, stickHeight };
    } else if (control === "page:Preferences") return { dark: value[0], calm: value[1] };
    return value[0];
  }
  if (control === "mouse:" && Array.isArray(value)) {
    const [x, y, held, width, height, wheel] = value;
    const buttons = ["Left", "Right", "Middle", "Back", "Forward"].filter((_, i) => held & (1 << i));
    return { x, y, buttons, width, height, wheel };
  }
  return value;
}

export function follow<T extends { tell(wheel?: number): void }>(watching: Set<T>, element: (scene: T) => HTMLElement) {
  const night = matchMedia("(prefers-color-scheme: dark)"), calm = matchMedia("(prefers-reduced-motion: reduce)");
  let hand: { readonly x: number; readonly y: number; readonly on: T | null; readonly buttons: number } | undefined;

  const place: Watch = (_, { left, top, width, height }, size) => {
    const real = devicePixelRatio, { clientWidth: wide } = document.documentElement;
    return [...size, real * (left + width / 2 - wide / 2), real * (innerHeight / 2 - top - height / 2), real * wide, real * innerHeight, real];
  };

  function scrolled(scene: HTMLElement, own: DOMRect) {
    const root = document.scrollingElement ?? document.documentElement, at = root.scrollTop;
    let stuck: HTMLElement | null = scene;
    while (stuck && getComputedStyle(stuck).position !== "sticky") stuck = stuck.parentElement;
    const section = ((stuck ? stuck.parentElement : scene.closest<HTMLElement>("section") ?? scene.parentElement) ?? scene).getBoundingClientRect();
    const held = stuck ? [parseFloat(getComputedStyle(stuck).top) || 0, stuck.offsetHeight] : [0, 0];
    return [at, root.scrollHeight - innerHeight, innerHeight, at + section.top, section.height, at + own.top, own.height, ...held].map(n => n * devicePixelRatio);
  }
  function wishes(scene: HTMLElement) {
    const { colorScheme } = getComputedStyle(scene), dark = colorScheme.includes("dark");
    return [dark === colorScheme.includes("light") ? night.matches : dark, calm.matches];
  }
  function pointed(scene: HTMLElement, { left, top, width, height }: DOMRect, size: readonly number[]) {
    if (!hand) return null;
    const real = devicePixelRatio;
    return [real * (hand.x - left - width / 2), real * (top + height / 2 - hand.y), hand.on && element(hand.on) === scene ? hand.buttons : 0, size[0] ?? width * real, size[1] ?? height * real, 0];
  }
  const facts: Readonly<Record<string, Watch | undefined>> = { "page:Scroll": scrolled, "page:Area": place, "mouse:": pointed, "page:Preferences": wishes };

  let soon = false;
  function moved() {
    if (soon || !watching.size) return;
    soon = true;
    requestAnimationFrame(() => {
      soon = false;
      for (const scene of watching) scene.tell();
    });
  }
  addEventListener("scroll", moved, { capture: true, passive: true });
  addEventListener("resize", moved);
  for (const wish of [night, calm]) wish.addEventListener("change", moved);

  const holds = ({ left, right, top, bottom }: DOMRect, { x, y }: { readonly x: number; readonly y: number }) => x >= left && x <= right && y >= top && y <= bottom;
  function underneath(at: { x: number; y: number }) {
    return [...watching].filter(scene => holds(element(scene).getBoundingClientRect(), at)).at(-1) ?? null;
  }
  function point(event: PointerEvent) {
    if (!event.isPrimary) return;
    const { type, clientX: x, clientY: y } = event;
    const buttons = type === "pointercancel" || type === "pointerup" ? 0 : event.pointerType === "touch" ? 1 : event.buttons;
    const before = hand, on = buttons ? type === "pointerdown" ? underneath({ x, y }) : before?.on ?? null : null;
    hand = { x, y, on, buttons };
    if (before?.buttons !== buttons) (on ?? before?.on)?.tell();
    moved();
  }
  addEventListener("blur", () => {
    if (!hand?.on) return;
    const { on } = hand;
    hand = { ...hand, on: null, buttons: 0 };
    on.tell();
  });
  addEventListener("wheel", (event: WheelEvent) => {
    const at = { x: event.clientX, y: event.clientY };
    hand = { ...at, on: hand?.on ?? null, buttons: hand?.buttons ?? 0 };
    const unit = event.deltaMode === 1 ? 1 / 3 : event.deltaMode === 2 ? 1 : 1 / 84;
    underneath(at)?.tell(-event.deltaY * unit);
  }, { capture: true, passive: true });
  for (const type of ["pointermove", "pointerdown", "pointerup", "pointercancel"] as const) addEventListener(type, point, { capture: true, passive: true });

  function news(scene: HTMLElement, size: readonly number[], watches: readonly string[], told: Record<string, readonly unknown[]>, wheel = 0) {
    const own = scene.getBoundingClientRect(), changes: Record<string, readonly unknown[]> = {};
    for (const name of watches) {
      const value = facts[name]?.(scene, own, size), old = told[name];
      if (value && !value.every((n, i) => n === old?.[i])) changes[name] = told[name] = value;
    }
    const mouse = told["mouse:"];
    if (wheel && mouse && watches.includes("mouse:")) changes["mouse:"] = [...mouse.slice(0, 5), wheel];
    return changes;
  }
  return { facts, moved, news };
}
