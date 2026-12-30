import type { Files } from "./engine/api.js";
import { sources, type Checked, type Reply, type Sources } from "./engine/typing.js";

export class Checker {
  private worker?: Worker;
  private pending = Promise.resolve();
  private last?: { key: string; value: Promise<Checked> };

  check(files: Files) {
    const project = sources(files), key = JSON.stringify(project);
    if (this.last?.key === key) return this.last.value;
    const value = this.pending.then(() => {
      if (this.last?.key !== key) throw new Error("Superseded edit");
      return this.send(project);
    });
    this.last = { key, value };
    this.pending = value.then(() => {}, () => {});
    return value;
  }

  private send(project: Sources) {
    const worker = this.worker ??= new Worker(new URL("../engine/checker.js", import.meta.url), { type: "module" });
    return new Promise<Checked>((done, fail) => {
      worker.onmessage = ({ data }: MessageEvent<Reply>) => {
        if ("problem" in data) {
          const { file, line, message } = data.problem;
          fail(Object.assign(new Error(message), { file: file.startsWith("libraries/") ? file : "nodes/" + file, line }));
        } else done(data.data);
      };
      worker.onerror = event => {
        worker.terminate();
        this.worker = this.last = undefined;
        fail(new Error(event.message));
      };
      worker.postMessage(project);
    });
  }
}
