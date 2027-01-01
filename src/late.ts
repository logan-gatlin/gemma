import type { Picture } from "../libraries/core/index.ts";
import type { Stored } from "../libraries/graphics/pass-worker.ts";
import type { Derived, Fail, Fault, Frame, Late, Pictures, Remote, Shared, Values } from "./types.ts";

interface Surroundings extends Pick<Shared & Values, "clocks" | "enter" | "graph" | "leave" | "probe" | "Retold" | "trace" | "troubleOf" | "watch">, Pick<Pictures, "grow" | "hold" | "isPlain"> { readonly fail: Fail }

export default (api: Surroundings) => {
  "use strict";
  const { clocks, enter, graph, grow, hold, isPlain, leave, probe, Retold, trace, troubleOf, watch } = api, fail: Fail = api.fail;


  const making = new Set<object>();
  let preparing = false, previewing = false;
  watch.interrupted = () => {
    making.clear();
    preparing = previewing = false;
  };
  function forFace<T>(work: () => T) {
    const before = previewing;
    previewing = true;
    try { return work(); } finally { previewing = before; }
  }
  function prepare<T>(work: () => T) {
    const before = preparing;
    preparing = true;
    try {
      return work();
    } catch (error) {
      if (error instanceof Retold && error.failed) return error;
      throw error;
    } finally {
      preparing = before;
    }
  }

  function notice(error: InstanceType<typeof Retold>) {
    if (previewing) return;
    if (watch.blame) watch.blame(error, preparing);
    else if (watch.run) {
      if (!preparing) watch.run.readFault ??= { by: error.by, message: error.message };
    } else if (error.failed && (!preparing || !graph.compiled)) graph.live?.blame(error);
  }

  class Undrawn<T extends object> implements Late<T> {
    readonly remote: Remote | null;
    readonly size: number;
    samples: T | null;
    #make: (() => T) | null;
    #maker?: Pick<Frame, "id" | "step" | "raw" | "clock"> | null;
    #layered?: boolean;
    #expired?: string;
    readFault?: Fault;
    failed?: InstanceType<typeof Retold>;
    readonly #outlives?: () => unknown;
    #kept?: unknown;
    constructor(make: (() => T) | null, size: number, samples: T | null = null, remote: Remote | null = null, outlives?: () => unknown, user = false) {
      this.#make = user && make ? () => clocks.data(make) : make;
      this.#outlives = outlives;
      this.remote = remote;
      this.size = size;
      this.samples = samples;
      const { node } = watch;
      if (!make || !node?.raw) return;
      const { id, step, raw, clock } = node;
      this.#maker = { id, step, raw, clock };
    }
    get layered() {
      return this.#layered ??= !this.#outlives && !!this.#maker?.raw?.some(value => !isPlain(value));
    }
    get origin() { return this.#kept ?? this.#maker?.raw; }
    #run<R>(work: () => R) {
      const frame = this.#maker, maker = frame ? graph.live.plan.get(frame.id) : undefined, expired = this.#expired ?? (this.#outlives ? null : maker?.timeout?.error);
      if (expired) throw new Retold(expired);
      const reader = watch.node, own = frame, shut = !!reader?.shut;
      if (reader) reader.shut = false;
      if (own) enter(own.step, own.raw, { data: this, clock: own.clock });
      const start = probe.on ? probe.now() : 0, at = clocks.wall();
      try {
        const result = own?.clock ? clocks.within(own.clock, work, () => {}) : work();
        if (this.failed) throw this.failed;
        if (own) watch.finished++;
        return result;
      } catch (error) {
        if (frame && !previewing && !this.remote && !troubleOf(error).passing) {
          this.failed = error instanceof Retold && error.by ? error : new Retold(trace(error), frame.id, this);
          this.#shut();
          return this.#fault();
        }
        throw error;
      } finally {
        const needed = watch.node?.proofs;
        if (own) leave(reader);
        if (own && reader && needed) for (const proof of needed) (reader.proofs ??= new Set()).add(proof);
        if (reader) reader.shut = shut;
        if (maker && maker.id !== reader?.id) probe.ran("execute", maker.id, clocks.wall() - at);
        if (probe.on && maker && maker.id !== reader?.id) probe.add(previewing || probe.preview ? "preview" : "execute", maker.id, start);
      }
    }
    #fault(): never {
      notice(this.failed!);
      throw this.failed;
    }
    read() {
      const reader = watch.node?.data;
      try {
        if (this.readFault) notice(new Retold(this.readFault.message, this.readFault.by));
        if (this.failed) return this.#fault();
        if (making.has(this)) {
          this.failed = new Retold("The function for data cannot read the picture it is making.", this.#maker?.id, this);
          return this.#fault();
        }
        if (!this.samples) {
          making.add(this);
          try {
            this.samples = this.#run(this.#make ?? fail("media", "nothing makes it"));
          } finally {
            making.delete(this);
          }
          this.#shut();
          grow(this.size);
        }
        return this.samples;
      } finally {
        const fault = this.readFault ?? this.failed;
        if (reader && reader !== this && fault) reader.readFault ??= { by: fault.by, message: fault.message };
      }
    }
    #shut() {
      this.#make = this.#maker = null;
    }
    keep() {
      const { remote } = this;
      if (remote) {
        this.#run(() => remote.keep());
        this.#maker = null;
        return;
      }
      if (this.#outlives) {
        this.#kept = this.#outlives();
        hold(this.#kept);
        this.#maker = null;
      }
      if (this.layered) prepare(() => this.read());
    }
    glance(...view: Parameters<Remote["glance"]>) {
      return this.#run(() => this.remote?.glance(...view));
    }
    send() {
      const { remote } = this;
      return remote ? this.#run(() => remote.send()) : undefined;
    }
    turned(format: Stored) {
      const { remote } = this;
      return !this.samples && remote ? this.#run(() => remote.read(format)) : undefined;
    }
    expire(error: string) { this.#expired = error; }
    failure() {
      try {
        this.read();
        return null;
      } catch (error) {
        if (!this.#maker && !this.failed) throw error;
        return trace(error);
      }
    }
  }

  class Unmade extends Undrawn<Picture> {
    readonly from: Derived | null;
    constructor(make: (() => Picture) | null, from: Derived | null = null, user = false) {
      super(make, 0, null, null, from ? () => from.sources : undefined, user);
      this.from = from;
    }
    override get origin() { return this.from?.sources ?? super.origin; }
  }

  const isLate = <T extends object>(data: Late<T> | T | undefined): data is Late<T> => data instanceof Undrawn;
  const isUnmade = (data: unknown): data is Unmade => data instanceof Unmade;

  return { prepare, forFace, Undrawn, Unmade, isLate, isUnmade };
};
