import ts from "typescript6";
import { NodeError, readNode } from "../../reader/index.ts";
import type { Checker } from "typescript/async";
import type { SourceFile } from "typescript/ast";
import type { Files } from "../site/docs/engine/api.ts";
import type { Checked, Reply, Sources } from "../site/docs/engine/typing.ts";
import { adapter } from "./adapter.ts";

declare const LIBRARIES: Files;
const declarations = LIBRARIES;
const base = "/example/";
const options: ts.CompilerOptions = {
  strict: true, allowJs: true, checkJs: true, skipLibCheck: true, noLib: true,
  allowImportingTsExtensions: true, noEmit: true, types: [], module: ts.ModuleKind.Preserve,
  target: ts.ScriptTarget.ESNext, paths: { "@gemma/*": ["/types/@gemma/*"] },
};

function service() {
  const versions = new Map<string, number>(), snapshots = new Map<string, ts.IScriptSnapshot>();
  const write = (path: string, code: string) => {
    snapshots.set(path, ts.ScriptSnapshot.fromString(code));
    versions.set(path, (versions.get(path) ?? 0) + 1);
  };
  for (const [name, code] of Object.entries(declarations)) write(name, code);
  const files = new Map<string, string>();
  const session = ts.createLanguageService({
    getCompilationSettings: () => ({ ...options, noImplicitAny: [...files.keys()].some(file => file.endsWith(".ts")) }),
    getScriptFileNames: () => [...snapshots.keys()],
    getScriptVersion: path => String(versions.get(path)),
    getScriptSnapshot: path => snapshots.get(path),
    getCurrentDirectory: () => base,
    getDefaultLibFileName: () => "",
    fileExists: path => snapshots.has(path),
    readFile: path => files.get(path) ?? declarations[path],
  });
  return (sources: Files) => {
    for (const path of files.keys()) if (!Object.hasOwn(sources, path.slice(base.length))) {
      files.delete(path);
      snapshots.delete(path);
    }
    for (const [name, code] of Object.entries(sources)) {
      const path = base + name;
      if (files.get(path) === code) continue;
      files.set(path, code);
      write(path, code);
    }
    return session.getProgram()!;
  };
}

type Mappings = { decodeMappings(text: string): Iterable<{ generatedLine: number; sourceLine?: number }> };
function emit(fileName: string, source: string) {
  const { outputText, sourceMapText } = ts.transpileModule(source, {
    fileName, compilerOptions: { target: options.target, module: options.module, sourceMap: true },
  });
  const lines: number[] = [];
  for (const { generatedLine, sourceLine } of (ts as typeof ts & Mappings).decodeMappings(JSON.parse(sourceMapText!).mappings))
    if (sourceLine !== undefined) lines[generatedLine] ??= sourceLine + 1;
  return { lines, code: outputText.slice(0, outputText.lastIndexOf("//# sourceMappingURL=")) };
}

let update: ReturnType<typeof service>;
export async function check({ files, entries }: Sources): Promise<Reply> {
  const data: Checked = { signatures: {}, files: {}, lines: {} };
  let file = "";
  try {
    const program = (update ??= service())(files);
    for (file of Object.keys(files)) {
      const source = program.getSourceFile(base + file)!;
      const issue = program.getSyntacticDiagnostics(source)[0] ?? program.getSemanticDiagnostics(source)[0];
      if (issue) return { problem: { file, line: source.getLineAndCharacterOfPosition(issue.start ?? 0).line + 1, message: ts.flattenDiagnosticMessageText(issue.messageText, "\n") } };
      const made = emit(file, files[file]);
      data.files[file] = made.code;
      for (const [kind, path] of Object.entries(entries)) if (path === file) data.lines[kind] = made.lines;
    }
    const checker = adapter(program);
    for (const [kind, path] of Object.entries(entries)) {
      file = path;
      const source = program.getSourceFile(base + file);
      if (!source) throw new Error("Missing node " + file);
      data.signatures[kind] = await readNode(source as unknown as SourceFile, checker as unknown as Checker);
    }
    return { data };
  } catch (error) {
    const message = error instanceof Error ? error.message : String(error);
    if (error instanceof NodeError) return { problem: { file: error.file.slice(base.length), line: error.line, message } };
    return { problem: { file, message } };
  }
}

if (typeof WorkerGlobalScope !== "undefined" || typeof Bun !== "undefined" && !Bun.isMainThread) {
  self.onmessage = async ({ data }: MessageEvent<Sources>) => self.postMessage(await check(data));
}
