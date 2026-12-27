const root = document.documentElement, page = [...document.querySelectorAll<HTMLElement>("main, body > footer, header.bar")];

export function hold(on: boolean, bar = false) {
  if (on) root.style.setProperty("--gap", `${innerWidth - root.clientWidth}px`);
  root.classList.toggle("held", on);
  for (const one of page) one.inert = on && (bar || !one.matches("header"));
}
