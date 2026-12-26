const shader = /\bfn\s+\w+\s*\(|@group\s*\(|\bvar\s*<|^[ \t]*input[ \t]+\w+[ \t]*:/m, before = /^(?:return|typeof|case|in|of|do|else|void|delete|new|throw|yield|await|[(,=:[!&|?{};+\-*%<>~^])?$/;
const token = /\/\/.*|\/\*[^]*?\*\/|"(?:[^"\\\n]|\\[^])*"|'(?:[^'\\\n]|\\[^])*'|[\w$]+|\s+|[^]/y, pattern = /\/(?:[^\\/[\n]|\\.|\[(?:[^\]\\\n]|\\.)*\])+\/\w*/y, chunk = /(?:[^`\\$]|\\[^]|\$(?!\{))*/y;

function wordless(parts: readonly string[]) {
  let inside = 0;
  return parts.map(part => part.replace(/\n|\\n|:?\/\/|\/\*|\*\/|\\?[^]/g, sign => {
    const line = inside < 0, block = inside > 0;
    if (sign === "\n" || sign === "\\n") {
      if (line) inside = 0;
      return sign;
    }
    if (sign === "//" && !inside) inside = -1;
    else if (sign === "/*" && !line) inside++;
    else if (sign === "*/" && block) inside--;
    else if (inside) return "";
    return sign;
  }));
}

export interface Shader { readonly texts: readonly string[]; readonly inner: readonly string[] }
export function hushed(code: string, note: (shader: Shader) => void = () => {}) {
  if (!shader.test(code)) return code;
  let at = 0;
  const take = (sign: RegExp) => {
    sign.lastIndex = at;
    const [found = ""] = sign.exec(code) ?? [];
    at += found.length;
    return found;
  };
  function template() {
    const start = ++at, texts: string[] = [], inner: string[] = [];
    for (;;) {
      texts.push(take(chunk));
      if (code[at] !== "$") break;
      at += 2;
      inner.push(`\${${plain(true)}}`);
      at++;
    }
    if (at >= code.length) {
      at = start;
      return "`";
    }
    at++;
    const whole = shader.test(texts.join("0")), said = whole ? wordless(texts) : texts;
    if (whole) note({ texts: said, inner: inner.map(text => text.slice(2, -1)) });
    return `\`${said.map((text, i) => text + (inner[i] ?? "")).join("")}\``;
  }
  function plain(within = false): string {
    let out = "", last = "", deep = 0;
    while (at < code.length) {
      if (code[at] === "`") {
        out += template();
        last = "`";
        continue;
      }
      const from = at, found = take(token), regex = found === "/" && before.test(last);
      if (within && found === "}" && !deep--) {
        at = from;
        break;
      }
      if (found === "{") deep++;
      if (regex) {
        at = from;
        out += take(pattern) || take(token);
        last = "0";
      } else if (/^["']./.test(found)) {
        const whole = shader.test(found), said = whole ? wordless([found.slice(1, -1)]) : [found.slice(1, -1)];
        if (whole) note({ texts: said, inner: [] });
        out += found[0] + said.join("") + found[0];
        last = found;
      } else {
        out += found;
        if (!/^(?:\s|\/[/*])/.test(found)) last = found;
      }
    }
    return out;
  }
  return plain();
}
