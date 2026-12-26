import type { Stored } from "../libraries/graphics/pass-worker.ts";
import type { Columns, Draft, Fail, Frame, Late, Pictures, Pixels, Remote, Shared, Values } from "./types.ts";

interface Surroundings extends Pick<Shared & Values, "clocks" | "enter" | "graph" | "leave" | "probe" | "Retold" | "trace" | "troubleOf" | "watch">, Pick<Pictures, "grow" | "hold" | "isPlain"> { readonly fail: Fail }

export default (api: Surroundings) => {
  "use strict";
  const { clocks, enter, graph, grow, hold, isPlain, leave, probe, Retold, trace, troubleOf, watch } = api, fail: Fail = api.fail;

  const pairOf = ({ both, whole, at, outer }: Draft): NonNullable<Frame["all"]> => () => whole?.({ at, outer }) ?? [both?.[0] ?? {}, Object.freeze({ ...both?.[1], item: 0 })];

  class Undrawn<T extends Pixels | Columns> implements Late<T> {
    readonly remote: Remote | null;
    readonly size: number;
    samples: T | null;
    #make: (() => T) | null;
    #maker?: Frame | null;
    #clock?: Frame["clock"];
    #all?: Frame["all"];
    timed = false;
    age = 0;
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
      const { node } = watch;
      if (!make || !node?.raw) return;
      this.#maker = node;
      if (remote || outlives) return;
      node.step.media.makes = true;
      this.#all = node.all ?? (node.draft && pairOf(node.draft));
    }
    get open() { return !!this.#all; }
    get layered() {
      return this.#layered ??= !this.#outlives && !!this.#maker?.raw?.some(value => !isPlain(value));
    }
    get origin() { return this.#kept ?? this.#maker?.raw; }
    #run<R>(work: () => R) {
      const frame = this.#maker, maker = frame ? graph.live.plan.get(frame.id) : undefined, expired = this.#expired ?? (this.#outlives ? null : maker?.timeout?.error);
      if (expired) throw new Retold(expired);
      const reader = watch.node, own = frame && reader !== frame ? frame : null, shut = !!reader?.shut;
      if (reader) reader.shut = false;
      const clock = this.#clock ?? own?.clock;
      if (own) enter(own.step, own.raw, { data: this, clock, all: this.#all });
      const start = probe.on ? probe.now() : 0;
      try {
        const result = own && clock ? clocks.within(clock, work, () => { own.step.media.timed = this.timed = true; }) : work();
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
        if (!this.timed) this.#shut();
        grow(this.size);
      }
      return this.samples;
    }
    #shut() {
      this.#make = this.#maker = null;
      this.#all = undefined;
    }
    end() {
      try {
        this.read();
      } catch (error) {
        if (troubleOf(error).passing) return;
        this.expire(trace(error));
      }
      this.#shut();
    }
    again(clock: Frame["clock"]) {
      const next = new Undrawn<T>(this.#make, this.size, null, null, this.#outlives);
      next.#maker = this.#maker;
      next.#clock = clock;
      next.#all = this.#all;
      next.age = this.age;
      return next;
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

  return { Undrawn, isLate, pairOf };
};
