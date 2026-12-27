interface Token { text: string; type: string; at: number; end: number; depth: number }
const KEYWORDS = new Set("async await break case catch class const continue default delete do else export extends finally for function if import in instanceof let new return static super switch this throw try typeof var void while yield".split(" "));
const VALUES = new Set(["true", "false", "null", "undefined", "NaN", "Infinity"]);
const WORD = /[\p{L}\p{N}_$]+/uy, NUMBER = /0[xob][\da-f_]+n?|(?:\d[\d_]*\.?[\d_]*|\.\d[\d_]*)(?:e[+-]?\d+)?n?/iy, SPACE = /\s+/y;
const REGEX = /\/(?:\\.|\[(?:\\.|[^\]\\\n])*\]|[^/\\\n[])+\/[a-z]*/y, STRING = /"(?:\\[\s\S]|[^"\\\n])*"?|'(?:\\[\s\S]|[^'\\\n])*'?/y;
const PUNCT = /=>|\.\.\.|\?\.|[-+*/%&|^!=<>?~]+|[\s\S]/y;

export function tokens(source: string) {
  const found: Token[] = [], braces: string[] = [];
  let at = 0, last: Token | undefined;
  const put = (type: string, end: number) => {
    const token = { type, text: source.slice(at, end), at, end, depth: 0 };
    found.push(token);
    at = end;
    if (type !== "space" && type !== "comment") last = token;
    return token;
  };
  const match = (pattern: RegExp) => {
    pattern.lastIndex = at;
    return pattern.exec(source)?.[0].length ?? 0;
  };
  const template = (open: number) => {
    let end = at + open;
    for (; end < source.length; end++) {
      if (source[end] === "\\") end++;
      else if (source[end] === "`") return put("string", end + 1);
      else if (source.startsWith("${", end)) {
        braces.push("`");
        return put("string", end + 2);
      }
    }
    return put("string", source.length);
  };
  while (at < source.length) {
    const letter = source[at], next = source[at + 1];
    let size;
    if ((size = match(SPACE))) put("space", at + size);
    else if (letter === "/" && next === "/") {
      const end = source.indexOf("\n", at);
      put("comment", end < 0 ? source.length : end);
    } else if (letter === "/" && next === "*") {
      const end = source.indexOf("*/", at + 2);
      put("comment", end < 0 ? source.length : end + 2);
    } else if (letter === "`") template(1);
    else if (letter === "}" && braces.at(-1) === "`") {
      braces.pop();
      template(1);
    } else if (letter === '"' || letter === "'") put("string", at + match(STRING));
    else if ((size = /[\d.]/.test(letter) && !(letter === "." && !/\d/.test(next)) ? match(NUMBER) : 0)) put("number", at + size);
    else if ((size = match(WORD))) {
      const text = source.slice(at, at + size), member = last?.text === "." || last?.text === "?.";
      put(member ? "name" : KEYWORDS.has(text) ? "keyword" : VALUES.has(text) ? "value" : "name", at + size);
    } else if (letter === "/" && !(last && (["name", "number", "string", "value"].includes(last.type) || [")", "]", "}"].includes(last.text))) && (size = match(REGEX))) put("regex", at + size);
    else {
      const { text } = put("mark", at + match(PUNCT));
      if (text === "{") braces.push("{");
      else if (text === "}") braces.pop();
    }
  }
  const own = solid(found);
  for (const [i, token] of own.entries()) {
    if (token.type !== "name") continue;
    const { text } = token, before = own[i - 1], next = own[i + 1];
    if (text === "from" && next?.type === "string" || text === "as" && ["*", "name", "keyword"].some(kind => before?.text === kind || before?.type === kind) || text === "of" && before && ["name", "mark"].includes(before.type) && /[\w\]}]$/.test(before.text) && next && !/^[,;:.)=]$/.test(next.text)) token.type = "keyword";
  }
  return found;
}

const solid = (list: Token[]) => list.filter(({ type }) => type !== "space" && type !== "comment");
const OPEN = new Set(["(", "[", "{"]), SHUT = new Set([")", "]", "}"]);

function depths(list: Token[]) {
  let depth = 0;
  for (const token of list) {
    if (token.type === "string") {
      const opens = token.text.endsWith("${"), shuts = token.text.startsWith("}");
      if (shuts) depth--;
      token.depth = depth;
      if (opens) depth++;
    } else if (token.type !== "mark") token.depth = depth;
    else if (OPEN.has(token.text)) token.depth = depth++;
    else token.depth = SHUT.has(token.text) ? --depth : depth;
  }
  return list;
}

const unquoted = (text: string): string => JSON.parse(text[0] === "'" ? '"' + text.slice(1, -1).replaceAll('"', '\\"') + '"' : text);
const lines = (text: string) => text.replace(/[^\n]+/g, "");

function bound(list: Token[]) {
  const names = [];
  for (const [i, { type, text }] of list.entries()) {
    if (type !== "name" || list[i + 1]?.text === ":") continue;
    const before = list[i - 1]?.text;
    if (before === undefined || ["{", "[", ",", ":", "..."].includes(before)) names.push(text);
  }
  return names;
}

function specifiers(list: Token[]) {
  const pairs: [string, string][] = [];
  for (let i = 0; i < list.length; i++) {
    if (!["name", "keyword", "string"].includes(list[i].type)) continue;
    const from = list[i].text, renamed = list[i + 1]?.text === "as";
    pairs.push([from, renamed ? list[i += 2].text : from]);
  }
  return pairs;
}

export function compiled(source: string, late = new Set<string>()) {
  const list = depths(solid(tokens(source))), edits: [number, number, string][] = [], exported = new Map<string, string>(), needs: string[] = [];
  const edit = (from: number, to: number, text: string) => edits.push([from, to, text + lines(source.slice(from, to))]);
  const until = (i: number) => {
    while (list[i] && list[i].type !== "string") i++;
    let end = i + 1;
    if (list[end]?.text === "with") while (list[end++].text !== "}");
    if (list[end]?.text === ";") end++;
    return [i, end];
  };
  const place = (i: number) => list[i]?.at ?? source.length;
  for (let i = 0; i < list.length; i++) {
    const { text, depth, at, type } = list[i], next = list[i + 1];
    if (type !== "keyword") continue;
    if (text === "import" && next?.text === "(") edit(at, at + 6, "$load");
    else if (text === "import" && next?.text === ".") edit(at, list[i + 2].end, "$meta");
    if (depth || i && !/[;}]/.test(list[i - 1].text) && !source.slice(list[i - 1].end, at).includes("\n")) continue;
    if (text === "import" && ![".", "("].includes(next?.text)) {
      const [path, end] = until(i), needed = `$require(${list[path].text})`, parts = list.slice(i + 1, path);
      needs.push(unquoted(list[path].text));
      const star = parts.findIndex(({ text }) => text === "*"), open = parts.findIndex(({ text }) => text === "{"), wanted: string[] = [];
      if (parts[0]?.type === "name") wanted.push(`default: ${parts[0].text}`);
      if (open >= 0) wanted.push(...specifiers(parts.slice(open + 1, parts.findIndex(({ text }) => text === "}"))).map(([from, to]) => `${from}: ${to}`));
      if (late.has(needs.at(-1)!)) {
        const pairs = [...parts[0]?.type === "name" ? [["default", parts[0].text]] : [], ...open >= 0 ? specifiers(parts.slice(open + 1, parts.findIndex(({ text }) => text === "}"))) : []];
        const sets = [...star >= 0 ? [`${parts[star + 2].text} = $m;`] : [], ...pairs.map(([from, to]) => `try { ${to} = $m[${JSON.stringify(from)}]; } catch {}`)];
        if (sets.length) edit(at, list[end - 1].end, `let ${[...star >= 0 ? [parts[star + 2].text] : [], ...pairs.map(([, to]) => to)].join(", ")}; $late(${list[path].text}, $m => { ${sets.join(" ")} });`);
        else edit(at, list[end - 1].end, ";");
        i = end - 1;
        continue;
      }
      const makes = [star >= 0 && `${parts[star + 2].text} = ${needed}`, wanted.length && `{ ${wanted.join(", ")} } = ${needed}`].filter(Boolean);
      edit(at, list[end - 1].end, makes.length ? `const ${makes.join(", ")};` : needed + ";");
      i = end - 1;
    } else if (text === "export") {
      const kind = next.text;
      if (kind === "default") {
        const at3 = i + 2 + Number(list[i + 2]?.text === "async"), named = ["function", "class"].includes(list[at3]?.text) && list[at3 + 1]?.type === "name" && list[at3 + 1].text;
        if (named) {
          exported.set("default", named);
          edit(at, place(i + 2), "");
        } else edit(at, next.end, "$exports.default =");
      } else if (kind === "*" || kind === "{") {
        const shut = list.findIndex((token, at) => at > i && (kind === "*" ? token.type === "string" : token.text === "}")), from = kind === "*" || list[shut + 1]?.text === "from";
        if (!from) {
          for (const [local, name] of specifiers(list.slice(i + 2, shut))) exported.set(name, local);
          const end = list[shut + 1]?.text === ";" ? shut + 1 : shut;
          edit(at, list[end].end, ";");
          i = end;
          continue;
        }
        const [path, end] = until(i), needed = `$require(${list[path].text})`;
        needs.push(unquoted(list[path].text));
        if (kind === "*") edit(at, list[end - 1].end, list[i + 2].text === "as" ? `$exports.${list[i + 3].text} = ${needed};` : `$pass(${needed});`);
        else edit(at, list[end - 1].end, specifiers(list.slice(i + 2, shut)).map(([local, name]) => `$share(${JSON.stringify(name)}, () => ${needed}.${local});`).join(" "));
        i = end - 1;
      } else {
        edit(at, next.at, "");
        const word = kind === "async" ? i + 2 : i + 1;
        if (["function", "class"].includes(list[word].text)) {
          const name = list[word + 1].text === "*" ? list[word + 2].text : list[word + 1].text;
          exported.set(name, name);
          continue;
        }
        let from = i + 2, inside = true;
        for (let j = from; j <= list.length; j++) {
          const token = list[j], over = !token || !token.depth && (token.text === ";" || ["export", "import", "const", "let", "function"].includes(token.text) && source.slice(list[j - 1].end, token.at).includes("\n"));
          if (inside && (over || !token.depth && ["=", ","].includes(token.text))) {
            for (const name of bound(list.slice(from, j))) exported.set(name, name);
            inside = false;
          }
          if (over) break;
          if (!token.depth && token.text === ",") [from, inside] = [j + 1, true];
        }
      }
    }
  }
  let code = "", at = 0;
  for (const [from, to, text] of edits.sort(([a], [b]) => a - b)) {
    code += source.slice(at, from) + text;
    at = to;
  }
  const shares = Array.from(exported, ([name, local]) => `$share(${JSON.stringify(name)}, () => ${local});`).join("");
  return { code: shares + code + source.slice(at), needs };
}

export const parts = depths, plain = solid;

export function cut(source: string, name: string) {
  const list = depths(solid(tokens(source))), found = [];
  const close = (i: number, depth: number) => {
    while (list[i] && list[i].depth > depth) i++;
    return i;
  };
  for (const [i, { text, depth, type }] of list.entries()) {
    if (text !== name && text !== JSON.stringify(name)) continue;
    const before = list[i - 1], next = list[i + 1];
    if (before && ["function", "class", "const", "let", "*"].includes(before.text)) {
      let from = i - 1;
      while (["async", "export", "function", "*"].includes(list[from - 1]?.text)) from--;
      let end = i + 1;
      if (["const", "let"].includes(before.text)) {
        while (list[end] && !(list[end].depth === depth && list[end].text === ";")) end++;
      } else {
        while (!(list[end].depth === depth && list[end].text === "{")) end++;
        end = close(end + 1, depth);
      }
      found.push({ depth, from: list[from].at, to: list[end].end });
    } else if ((!before || ["{", ",", "async", "*", "get"].includes(before.text)) && [":", "(", ",", "}"].includes(next?.text) && (type === "name" || type === "string")) {
      let end = i;
      while (list[end + 1] && !(list[end + 1].depth < depth || list[end + 1].depth === depth && list[end + 1].text === "," || list[end + 1].depth === depth - 1)) end++;
      found.push({ depth: depth + 0.5, from: (["async", "*"].includes(before?.text) ? before : list[i]).at, to: list[end].end });
    }
  }
  return found.sort((a, b) => a.depth - b.depth)[0] ?? null;
}
