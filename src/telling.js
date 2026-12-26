import { join, sep } from "node:path";

export default ({ budget, here }) => {
  const LATE = "ERR_SCRIPT_EXECUTION_TIMEOUT", moves = [];

  class Retold extends Error {
    constructor(text) {
      super(text);
      this.text = text;
    }
  }

  class Refused extends TypeError {}

  const moved = (path, from, to) => path === from || path.startsWith(from) && /[\\/]/.test(path[from.length]) ? to + path.slice(from.length) : path;
  const clean = text => moves.reduce((text, [from, to]) => text.replaceAll(from + sep, to + sep), text).replace(/gemma:(?:\/\/)?(?=\/|[A-Z]:)/g, "").replace(/\?gemma=\d+/g, "");
  const seconds = ms => Number((ms / 1000).toPrecision(2)) + " s";

  function explain(error, locate = stack => stack) {
    if (error instanceof Retold) return error.text;
    if (error?.code === LATE) return `The code took longer than ${seconds(budget())} and was stopped.`;
    try {
      const [first] = error?.errors ?? [], place = (first ?? error)?.position;
      if (place) return clean((first ?? error).message + `\n    at ${place.file}:${place.line}:${place.column}`);
      const { message, name, stack } = Object(error);
      const text = typeof error === "string" ? error : typeof message === "string" ? message || name : "The code threw " + error;
      const lines = typeof stack === "string" ? locate(stack.replaceAll(here() + join("src", "ui.ts"), "ui.ts")).split("\n").filter(line => line.startsWith("    at ")) : [];
      const own = lines.filter(line => /[\\/]/.test(line) && !line.includes(here()));
      return clean([text || "Error", ...own.length || error instanceof Refused ? own : lines].join("\n"));
    } catch {
      return "The code threw something that cannot be read";
    }
  }

  return { LATE, moves, moved, seconds, explain, Retold, Refused };
};
