export type Path = (string | number)[];
export interface Span { path: Path; from: number; to: number }
export function mapped(source: string) {
  const spans: Span[] = [];
  let at = 0;
  const line = (place: number) => source.slice(0, place).split("\n").length;
  const wrong = (said: string): never => { throw Object.assign(new Error(said), { line: line(Math.min(at, source.length - 1)) }); };
  const gap = () => { while (/\s/.test(source[at] ?? "")) at++; };
  const token = () => {
    const found = /^(?:"(?:\\.|[^"\\\n])*"|-?\d+(?:\.\d+)?(?:[eE][+-]?\d+)?|true|false|null)/.exec(source.slice(at, at + 20000))?.[0];
    if (!found) return wrong(at >= source.length ? "The file ends too early." : `${JSON.stringify(source[at])} can't stand here.`);
    at += found.length;
    return JSON.parse(found);
  };
  const value = (path: Path): unknown => {
    gap();
    const from = at;
    let made: unknown;
    if (source[at] === "[" || source[at] === "{") {
      const list = source[at++] === "[", end = list ? "]" : "}";
      const parts: unknown[] | Record<string, unknown> = list ? [] : {};
      made = parts;
      gap();
      while (source[at] !== end) {
        const start = at;
        let key: string | number;
        if (Array.isArray(parts)) key = parts.length;
        else {
          if (source[at] !== '"') wrong(at >= source.length ? "The file ends too early." : "A name in quotes has to stand here.");
          key = token();
          gap();
          if (source[at] !== ":") wrong(`A colon is missing after "${key}".`);
          at++;
        }
        Reflect.set(parts, key, value([...path, key]));
        spans.find(({ path: own }) => own.length === path.length + 1 && own.every((part, i) => part === [...path, key][i]))!.from = line(start);
        gap();
        if (source[at] === ",") {
          at++;
          gap();
          if (source[at] === end) wrong("There is a comma with nothing after it.");
        } else if (source[at] !== end) wrong(at >= source.length ? "The file ends too early." : "A comma is missing.");
      }
      at++;
    } else made = token();
    spans.push({ path, from: line(from), to: line(at) });
    return made;
  };
  const made = value([]);
  gap();
  if (at < source.length) wrong("Something stands after the end.");
  const span = (...path: Path) => spans.find(({ path: own }) => own.length === path.length && own.every((part, i) => part === path[i]));
  const under = (line: number) => {
    const here = spans.filter(({ from, to }) => from <= line && line <= to), alone = here.filter(({ from, to }) => from === to), deep = ({ path }: Span) => path.length;
    return (alone.length ? alone.sort((a, b) => deep(a) - deep(b)) : here.sort((a, b) => deep(b) - deep(a)))[0]?.path ?? [];
  };
  return { value: made, spans, span, at: under };
}
