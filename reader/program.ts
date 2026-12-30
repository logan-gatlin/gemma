import { resolve } from "node:path";
import { API, ModuleKind, ScriptTarget, formatDiagnostics } from "typescript/async";
import type { SourceFile } from "typescript/ast";

export async function programFor(api: API, base: string, roots: string[], files: Record<string, string> = {}, noImplicitAny = true) {
  if (!roots.length) throw new Error("Missing node files.");
  const snapshot = await api.createSnapshot({
    fileSystem: { kind: "layer", files },
    createPrograms: [{
      rootFiles: [roots[0], ...roots.slice(1)],
      compilerOptions: {
        strict: true, noImplicitAny, noEmit: true, skipLibCheck: true, allowJs: true, checkJs: true, allowImportingTsExtensions: true,
        target: ScriptTarget.ESNext, module: ModuleKind.Preserve, lib: ["lib.esnext.d.ts"], types: ["bun", "@webgpu/types"],
        paths: { "@gemma/*": [resolve(base, "libraries/*")] },
      },
    }],
  });
  const { program, checker } = snapshot.getProjects()[0];
  const errors = [...await program.getProgramDiagnostics(), ...await program.getGlobalDiagnostics(), ...await program.getSyntacticDiagnostics(), ...await program.getSemanticDiagnostics()];
  if (errors.length) throw new Error(formatDiagnostics(errors, program));
  async function source(path: string): Promise<SourceFile> {
    const file = await program.getSourceFile(path);
    if (!file) throw new Error("Cannot find the node " + path);
    return file;
  }
  return { program, checker, source };
}
