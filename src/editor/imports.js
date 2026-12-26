import { isBuiltin } from "node:module";
import { dirname, extname, join, relative, isAbsolute, sep } from "node:path";

const { entries, recursive, libraries, linked } = await Bun.stdin.json();
const scanners = new Map();
function scanned(file, text) {
  const extension = extname(file);
  const loader = extension === ".tsx" ? "tsx" : /ts$/.test(extension) ? "ts" : "jsx";
  if (!scanners.has(loader)) scanners.set(loader, new Bun.Transpiler({ loader }));
  return scanners.get(loader).scanImports(loader === "jsx" ? text : text.replace(/\b(?:(import)\s+type(?!\s+from\s*["'])|(export)\s+type(?=\s*[*{]))\b/g, "$1$2"));
}

const result = [];
for (const [entry, source, root] of entries) {
  const visited = new Set();
  const pending = [[entry, source]];
  while (pending.length) {
    const [file, text] = pending.pop();
    if (visited.has(file)) continue;
    visited.add(file);
    const imports = scanned(file, text ?? await Bun.file(file).text());
    for (const specifier of new Set(imports.map(i => i.path))) {
      let path;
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
          pending.push([path, null]);
      }
    }
  }
}
process.stdout.write(JSON.stringify(result));
