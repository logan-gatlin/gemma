type Place = { path: string; depth: number };
type Listener = (path: string, shown: boolean) => void;
let { path: here = location.hash.slice(1), depth = 0 }: Partial<Place> = history.state ?? {};
const before: string[] = [], heard = new Set<Listener>();
const tell = (shown: boolean) => { for (const hear of heard) hear(here, shown); };
const write = (how: "pushState" | "replaceState", state: Place) => {
  for (const where of [[`#${state.path}`], []]) try { history[how](state, "", ...where); return true; } catch { continue; }
  return false;
};
const mark = () => { try { history.replaceState({ depth, path: here }, ""); } catch { return; } };
mark();

export const listen = (hear: Listener) => heard.add(hear);
export const level = () => depth;
export function visit(path: string, { instead = false } = {}) {
  if (path !== here) {
    const next = depth + Number(!instead);
    if (!write(instead ? "replaceState" : "pushState", { depth: next, path }) && !instead) before.push(here);
    depth = next; here = path;
  }
  tell(false);
}
export function leave(otherwise: string, to = depth - 1) {
  const steps = depth - Math.max(0, to);
  if (steps < 1) return visit(otherwise, { instead: true });
  if (!before.length) return history.go(-steps);
  here = before.splice(-steps)[0];
  depth -= steps;
  tell(false);
}
window.addEventListener("popstate", ({ state, hasUAVisualTransition }) => {
  if (state) ({ depth, path: here } = state); else { depth++; here = location.hash.slice(1); mark(); }
  tell(hasUAVisualTransition === true);
});
