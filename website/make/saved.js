const KEY = "gemma-docs-place", get = async () => new DOMParser().parseFromString(await (await fetch(location.pathname)).text(), "text/html");
const blocks = page => [...page.querySelectorAll(".sheet")].map(sheet => [...sheet.children]);
const same = (a, b) => a.outerHTML === b.outerHTML;

function place() {
  const all = blocks(document).flat(), at = all.findIndex(block => block.getBoundingClientRect().bottom > innerHeight * 0.3);
  if (at < 0) return null;
  const heading = all.slice(0, at + 1).findLast(block => block.id && /^H/.test(block.tagName));
  return { path: location.pathname, id: heading?.id, after: at - (heading ? all.indexOf(heading) : 0), top: all[at].getBoundingClientRect().top };
}
function back({ id, after, top }) {
  const all = blocks(document).flat(), from = id ? all.findIndex(block => block.id === id) : 0, block = all[Math.min(all.length - 1, Math.max(0, from) + after)];
  if (block) scrollBy({ top: block.getBoundingClientRect().top - top, behavior: "instant" });
}

function pairs(old, now) {
  const rows = Array.from({ length: old.length + 1 }, () => new Uint16Array(now.length + 1));
  for (let i = old.length - 1; i >= 0; i--) for (let j = now.length - 1; j >= 0; j--) rows[i][j] = same(old[i], now[j]) ? rows[i + 1][j + 1] + 1 : Math.max(rows[i + 1][j], rows[i][j + 1]);
  const found = new Map();
  for (let i = 0, j = 0; i < old.length && j < now.length;) if (same(old[i], now[j])) found.set(now[j++], i++); else if (rows[i + 1][j] >= rows[i][j + 1]) i++; else j++;
  return found;
}

function put(old, now) {
  const examples = page => page.querySelector("#examples")?.textContent, live = blocks(document), [was, is] = [blocks(old), blocks(now)];
  const nav = page => page.querySelector(".ports")?.innerHTML;
  if (examples(old) !== examples(now) || nav(old) !== nav(now) || was.length !== is.length || live.some((sheet, i) => sheet.length !== was[i].length)) return false;
  const stay = place(), fresh = [];
  for (const [i, list] of is.entries()) {
    const kept = pairs(was[i], list), sheet = document.querySelectorAll(".sheet")[i];
    const made = list.map(block => {
      if (kept.has(block)) return live[i][kept.get(block)];
      const own = document.importNode(block, true);
      fresh.push(own);
      return own;
    });
    sheet.replaceChildren(...made);
  }
  if (stay) back(stay);
  document.dispatchEvent(new Event("saved"));
  for (const block of fresh) block.animate({ backgroundColor: ["#ffc52e90", "#ffc52e00"] }, { duration: 1600, easing: "ease-in" });
  return true;
}

let before = await get(), note;
try {
  const kept = JSON.parse(sessionStorage.getItem(KEY));
  sessionStorage.removeItem(KEY);
  if (kept?.path === location.pathname) {
    history.scrollRestoration = "manual";
    for (const wait of [0, 60, 400]) setTimeout(() => back(kept), wait);
  }
} catch {}

const news = new EventSource("/saved");
news.onmessage = async ({ data }) => {
  const { file, fault } = JSON.parse(data);
  note?.remove();
  if (fault) {
    note = Object.assign(document.createElement("p"), { className: "wrong", textContent: `${file}: ${fault}` });
    note.style.cssText = "position:fixed;z-index:50;left:16px;right:16px;bottom:16px";
    return document.body.append(note);
  }
  const now = await get(), whole = !/\.md$/.test(file) && !/examples/.test(file);
  if (!whole && now.documentElement.outerHTML === before.documentElement.outerHTML) return;
  if (!whole && put(before, now)) {
    before = now;
    return;
  }
  sessionStorage.setItem(KEY, JSON.stringify(place()));
  location.reload();
};
