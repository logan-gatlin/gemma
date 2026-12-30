export interface Entry {
  title: string; to: string; kind: string; page: string; more?: string; said: string; rest?: string;
}
const PLAIN = new Set("a an the is are was were be been am do does did how what which who when where why can could should would will i my me we our you your it its this that these those to of in on at by for with from and or as if so then than there here into onto out up off about over under not no one some any all get gets got have has had want need like let make makes made use uses using way work works thing things something".split(" "));
const letters = /[^\p{L}\p{N}]+/u;
export const namesOf = (title: string) => title.split(/, (?![^<(]*[)>])/).map(sign => sign.replace(/[<(].*$/s, ""));
export const wordsOf = (text: string) => text.replace(/([a-z\d])([A-Z])/g, "$1 $2").toLowerCase().split(letters).filter(Boolean);
const stem = (word: string) => word.length < 4 ? word : word.replace(/([^s])s$/, "$1").replace(/(?<=...)(?:ing|ed)$/, "").replace(/(?<=...)e$/, "");
const flat = (text: string) => text.replace(/[^\p{L}\p{N}]+/gu, "");
const count = (words: string[]) => {
  const found = new Map<string, number>();
  for (const word of words) found.set(word, (found.get(word) ?? 0) + 1);
  return found;
};

export function readied(entries: Entry[]) {
  const stock = new Set<string>();
  const all = entries.map(entry => {
    const parts = { title: wordsOf(entry.title), more: wordsOf(entry.more ?? ""), page: entry.kind === "page" ? [] : wordsOf(entry.page), said: wordsOf(entry.said), rest: wordsOf(entry.rest ?? "") };
    for (const words of Object.values(parts)) for (const word of words) stock.add(word);
    return { ...entry, names: entry.kind === "name" ? namesOf(entry.title.toLowerCase()) : [entry.title.toLowerCase()], parts: Object.fromEntries(Object.entries(parts).map(([part, words]) => [part, count(words)])), long: parts.title.filter(word => !PLAIN.has(word)).length };
  });
  return { all, stock: [...stock] };
}

const FIELDS = [["title", 7], ["more", 6], ["page", 1.6], ["said", 1.5], ["rest", 0.6]] as const;
function like(word: string, other: string) {
  if (word === other) return 1;
  if (stem(word) === stem(other)) return 0.9;
  return word.length > 1 && other.startsWith(word) ? 0.35 + 0.4 * word.length / other.length : 0;
}
function near(word: string, other: string) {
  if (Math.abs(other.length - word.length) > 1) return false;
  let i = 0, j = 0;
  while (i < word.length && word[i] === other[i]) i++;
  while (j < Math.min(word.length, other.length) - i && word.at(-1 - j) === other.at(-1 - j)) j++;
  return Math.max(word.length, other.length) - i - j <= 1 || word.length === other.length && word.length - i - j === 2 && word[i] === other[i + 1] && word[i + 1] === other[i];
}

export function ranked({ all, stock }: ReturnType<typeof readied>, asked: string) {
  const whole = asked.trim().toLowerCase().replace(/\(.*$/, ""), said = wordsOf(asked), telling = said.filter(word => !PLAIN.has(word)), words = [...new Set(telling.length ? telling : said)];
  if (!words.length) return { found: [], words };
  const meant = words.map(word => {
    const known = new Map(stock.map(other => [other, like(word, other)] as const).filter(([, share]) => share));
    if (!known.size && word.length > 3) for (const other of stock) if (near(word, other)) known.set(other, 0.6);
    const heads: boolean[] = [], points = all.map(({ parts, long }, i) => {
      let best = 0, more = 0;
      for (const [part, weight] of FIELDS) {
        let most = 0;
        for (const [other, share] of known) {
          const times = parts[part].get(other);
          if (times) most = Math.max(most, share * (part === "said" || part === "rest" ? 1 + 0.25 * Math.min(3, times - 1) : part === "title" ? 1.25 - 0.05 * Math.min(8, long) : 1));
        }
        if (part === "title") heads[i] = most >= 0.9;
        more += 0.15 * weight * most;
        best = Math.max(best, weight * most);
      }
      return best + more;
    });
    const held = points.filter(Boolean).length;
    return { points, heads, rare: Math.log(1 + all.length / (1 + held)) };
  });
  const close = flat(whole), full = meant.reduce((sum, { rare }) => sum + rare, 0);
  const found = all.map((entry, i) => {
    let sum = 0, share = 0, head = 0;
    for (const { points, heads, rare } of meant) if (points[i]) {
      sum += rare * points[i];
      share += rare;
      if (heads[i]) head += rare;
    }
    sum *= (share / full) ** 1.5 * (1 + head / full) * (entry.kind === "page" ? 1.2 : 1);
    const names = entry.kind === "name" ? entry.names : [], last = names.map(name => name.split(".").at(-1)!);
    let more = 0;
    if (entry.names.includes(whole)) more = 200;
    else if (entry.kind === "page" && words.length === 1 && stem(entry.names[0]) === stem(words[0])) more = 160;
    else if (whole.length > 1 && last.includes(whole)) more = 120;
    else if (words.length > 1 && ` ${entry.more} `.toLowerCase().includes(` ${whole} `)) more = 100;
    else if (words.length > 1 && ` ${entry.title} ${entry.said} `.toLowerCase().includes(` ${whole} `)) sum *= 1.5;
    if (!more && close.length > 2) more = 40 * Math.max(0, ...[...names, ...last].map(flat).filter(name => name.startsWith(close)).map(name => close.length / name.length));
    return [entry, sum, more] as const;
  }).filter(([, sum, more]) => sum || more).sort((a, b) => b[1] + b[2] - a[1] - a[2]), most = Math.max(0, ...found.map(([, sum]) => sum));
  return { found: found.filter(([, sum, more]) => more || sum > 0.2 * most).map(([entry]) => entry), words };
}

export function hits(text: string, words: string[]) {
  const found: [number, number][] = [];
  for (const { 0: word, index } of text.matchAll(/[\p{L}\p{N}]+/gu)) if (words.some(other => like(other, word.toLowerCase()))) found.push([index, index + word.length]);
  return found;
}
