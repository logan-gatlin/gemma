import { join, sep } from "node:path";
import type { Late, Trouble } from "./types.ts";

export default ({ budget, here, original }: { budget(): number; here(): string; original?(stack: string): string }) => {
  const moves: (readonly [from: string, to: string])[] = [];
  const troubleOf = (error: unknown): Trouble => typeof error === "object" && error || {};
  const tookTooLong = (error: unknown) => troubleOf(error).code === "ERR_SCRIPT_EXECUTION_TIMEOUT";

  class Retold extends Error {
    readonly text: string;
    readonly by?: string;
    readonly failed?: Late<unknown>;
    constructor(text: string, by?: string, failed?: Late<unknown>) {
      super(text);
      this.text = text;
      this.by = by;
      this.failed = failed;
    }
  }

  class Refused extends TypeError {}

  const moved = (path: string, from: string, to: string) => path === from || path.startsWith(from) && /[\\/]/.test(path[from.length]) ? to + path.slice(from.length) : path;
  const clean = (text: string) => moves.reduce((text, [from, to]) => text.replaceAll(from + sep, to + sep), text).replace(/gemma:(?:\/\/)?(?=\/|[A-Z]:)/g, "").replace(/\?gemma=\d+/g, "");
  const seconds = (ms: number) => Number((ms / 1000).toPrecision(2)) + " s";

  function explain(error: unknown, locate = (stack: string) => stack) {
    if (error instanceof Retold) return error.text;
    if (tookTooLong(error)) return `The code took longer than ${seconds(budget())} and was stopped.`;
    try {
      const known = Object(error) as Partial<BuildMessage & AggregateError>, first: Partial<BuildMessage> = known.errors?.[0] ?? known, place = first.position;
      if (place) return clean(first.message + `\n    at ${place.file}:${place.line}:${place.column}`);
      const { message, name, stack } = known;
      const text = typeof error === "string" ? error : typeof message === "string" ? message || name : "The code threw " + error;
      const frames = typeof stack === "string" ? locate(stack.replaceAll(here() + join("src", "ui.ts"), "ui.ts")) : "";
      const lines = (original?.(frames) ?? frames).split("\n").filter(line => line.startsWith("    at "));
      const own = lines.filter(line => /[\\/]/.test(line) && !line.includes(here()));
      return clean([text || "Error", ...own.length || error instanceof Refused ? own : lines].join("\n"));
    } catch {
      return "The code threw something that cannot be read";
    }
  }

  return { moves, moved, seconds, troubleOf, tookTooLong, explain, Retold, Refused };
};
