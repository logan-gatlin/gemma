let { path: here = location.hash.slice(1), depth = 0 } = history.state ?? {};
const before = [], heard = new Set();
const tell = shown => { for (const hear of heard) hear(here, shown); };
const write = (how, state) => {
  for (const where of [[`#${state.path}`], []]) try { history[how](state, "", ...where); return true; } catch { continue; }
  return false;
};
const mark = () => { try { history.replaceState({ depth, path: here }, ""); } catch { return; } };
mark();

export const listen = hear => heard.add(hear);
export const level = () => depth;
export function visit(path, { instead = false } = {}) {
  if (path !== here) {
    const next = depth + !instead;
    if (!write(instead ? "replaceState" : "pushState", { depth: next, path }) && !instead) before.push(here);
    depth = next; here = path;
  }
  tell(false);
}
export function leave(otherwise, to = depth - 1) {
  const steps = depth - Math.max(0, to);
  if (steps < 1) return visit(otherwise, { instead: true });
  if (!before.length) return history.go(-steps);
  here = before.splice(-steps)[0];
  depth -= steps;
  tell(false);
}
addEventListener("popstate", ({ state, hasUAVisualTransition }) => {
  if (state) ({ depth, path: here } = state); else { depth++; here = location.hash.slice(1); mark(); }
  tell(hasUAVisualTransition === true);
});
