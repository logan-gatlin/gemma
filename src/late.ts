import type { Stored } from "../libraries/graphics/pass-worker.ts";
import type { Columns, Fail, Frame, Late, Pictures, Pixels, Remote, Shared, Values } from "./types.ts";

interface Surroundings extends Pick<Shared & Values, "clocks" | "enter" | "graph" | "leave" | "probe" | "Retold" | "trace" | "watch">, Pick<Pictures, "grow" | "hold" | "isPlain"> { readonly fail: Fail }

export default (api: Surroundings) => {
  "use strict";
  const { clocks, enter, graph, grow, hold, isPlain, leave, probe, Retold, trace, watch } = api, fail: Fail = api.fail;

  class Undrawn<T extends Pixels | Columns> implements Late<T> {
    readonly remote: Remote | null;
    readonly size: number;
    samples: T | null;
    #make: (() => T) | null;
    #maker?: Frame | null;
    #layered?: boolean;
    #expired?: string;
    readonly #outlives?: () => unknown;
    #kept?: unknown;
    constructor(make: (() => T) | null, size: number, samples: T | null = null, remote: Remote | null = null, outlives?: () => unknown) {
      this.#make = make;
      this.#outlives = outlives;
      this.remote = remote;
      this.size = size;
      this.samples = samples;
      if (make && watch.node?.raw) this.#maker = watch.node;
    }
    get layered() {
      return this.#layered ??= !this.#outlives && !!this.#maker?.raw?.some(value => !isPlain(value));
    }
    get origin() { return this.#kept ?? this.#maker?.raw; }
    #run<R>(work: () => R) {
      const frame = this.#maker, maker = frame ? graph.live.plan.get(frame.id) : undefined, expired = this.#expired ?? (this.#outlives ? null : maker?.timeout?.error);
      if (expired) throw new Retold(expired);
      const reader = watch.node, own = frame && (reader?.id !== frame.id || reader.display) ? frame : null, shut = !!reader?.shut;
      if (reader) reader.shut = false;
      const clock = own && (own.step.media.last === own ? watch.moment : own.clock);
      if (own) enter(own.step, own.raw, { data: this, clock });
      const start = probe.on ? probe.now() : 0;
      try {
        const result = own && clock ? clocks.within(clock, work, () => { own.step.media.timed = true; }) : work();
        if (own) watch.finished++;
        return result;
      } finally {
        if (own) leave(reader);
        if (reader) reader.shut = shut;
        if (probe.on && maker && maker.id !== reader?.id) probe.add("execute", maker.id, start);
      }
    }
    read() {
      if (!this.samples) {
        this.samples = this.#run(this.#make ?? fail("media", "nothing makes it"));
        this.#make = this.#maker = null;
        grow(this.size);
      }
      return this.samples;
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
        hold(this.#kept, true);
        this.#maker = null;
      }
      if (this.layered) this.read();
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
        if (!this.#maker) throw error;
        return trace(error);
      }
    }
  }

  const isLate = <T extends Pixels | Columns>(data: Late<T> | T | undefined): data is Late<T> => data instanceof Undrawn;

  return { Undrawn, isLate };
};
