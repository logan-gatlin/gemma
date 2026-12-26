import { isBuiltin } from "node:module";
import { dirname, extname, join, relative, isAbsolute, sep } from "node:path";

interface Order {
  readonly entries: readonly (readonly [entry: string, source: string, root: string])[]; readonly recursive: boolean; readonly libraries: string | null; readonly linked: string | null;
}
type Loader = "tsx" | "ts" | "jsx";
const { entries, recursive, libraries, linked } = await Bun.stdin.json() as Order;
const scanners = new Map<Loader, Bun.Transpiler>();
function scanned(file: string, text: string) {
  const extension = extname(file);
  const loader = extension === ".tsx" ? "tsx" : /ts$/.test(extension) ? "ts" : "jsx";
  let scanner = scanners.get(loader);
  if (!scanner) scanners.set(loader, scanner = new Bun.Transpiler({ loader }));
  return scanner.scanImports(loader === "jsx" ? text : text.replace(/\b(?:(import)\s+type(?!\s+from\s*["'])|(export)\s+type(?=\s*[*{]))\b/g, "$1$2"));
}

const result = [];
for (const [entry, source, root] of entries) {
  const visited = new Set<string>();
  const pending: (readonly [file: string, text?: string])[] = [[entry, source]];
  for (let next; (next = pending.pop());) {
    const [file, text] = next;
    if (visited.has(file)) continue;
    visited.add(file);
    const imports = scanned(file, text ?? await Bun.file(file).text());
    for (const specifier of new Set(imports.map(i => i.path))) {
      let path: string | undefined;
      const builtin = isBuiltin(specifier) || specifier.startsWith("bun:");
      if (!builtin) {
        try { path = Bun.resolveSync(specifier, dirname(file)); } catch {}
        if (linked && specifier.startsWith("@gemma/") && path?.startsWith(linked + sep)) path = undefined;
        if (!path) {
          const [, name] = specifier.match(/^(?:@gemma|(?:\.\.\/)+libraries)\/(?!core$)(.+)$/) ?? [];
          if (libraries && name) try { path = Bun.resolveSync(join(libraries, name), libraries); } catch {}
        }
      }
      const local = specifier.startsWith(".") || isAbsolute(specifier);
      const name = !local && !builtin && !specifier.includes(":") && !specifier.startsWith("#")
        ? specifier.split("/").slice(0, specifier.startsWith("@") ? 2 : 1).join("/") : undefined;
      result.push({ entry, file, specifier, path, builtin: builtin || (!path && name === "@gemma/core"), name });
      if (recursive && local && path && /\.[cm]?[jt]sx?$/.test(path)) {
        const rel = relative(root, path);
        if (!rel.startsWith("..") && !isAbsolute(rel) && !rel.split("/").includes("node_modules"))
          pending.push([path]);
      }
    }
  }
}
process.stdout.write(JSON.stringify(result));
