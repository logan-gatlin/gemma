import type { Picture, Vector2 } from "../libraries/core/index.ts";
import type { Clocks, Door, Flight, Remote, Shown, Telling, Values } from "./types.ts";

interface Surroundings {
  readonly clocks: Clocks; readonly trace: Values["trace"]; readonly troubleOf: Telling["troubleOf"];
  ready(): boolean; news(): void; shown(): void; flush(): void; fitted(image: Picture, size: Vector2): Remote;
}

export default (api: Surroundings) => {
  "use strict";
  const { clocks, trace, troubleOf, ready, news, shown, fitted, flush } = api;
  const { closeSync } = process.getBuiltinModule("node:fs");
  const SOON = 2, LONG = 64;
  const houses: (() => Iterable<readonly [door: Door, now?: Shown]>)[] = [], left = new Map<{ readonly file: number }, Flight | null | undefined>();
  let timer: ReturnType<typeof setTimeout> | undefined, moved = 0;

  function settle(door: Door, image?: Picture | null, fault: string | null = null) {
    if (door.fault !== fault) news();
    Object.assign(door, { given: image, fault, made: null });
    moved = clocks.wall();
  }

  function attempt(door: Door, image: Picture | null, run: () => void) {
    try {
      run();
    } catch (error) {
      if (!troubleOf(error).passing) settle(door, image, trace(error));
    }
  }

  function land(door: Door, { image, ticket, done }: Flight) {
    if (!ticket.done()) return;
    door.flight = null;
    attempt(door, image, () => {
      if (!ticket.take(false) || !done()) return;
      settle(door, image);
      shown();
    });
  }

  function begin(door: Door, { image }: Shown) {
    const spot = door.take(image);
    if (!spot) return;
    if (!image) {
      spot.black();
      return settle(door, image);
    }
    const { width, height } = door;
    attempt(door, image, () => {
      if (door.made?.image !== image) door.made = { image, remote: fitted(image, [width, height]) };
      const ticket = door.made.remote.glance(width, height, false, { format: "rgbx8", place: () => spot.place });
      if (ticket) door.flight = { image, ticket, done: spot.done };
    });
  }

  function leave(holder: { readonly file: number }, flight?: Flight | null) {
    left.set(holder, flight);
  }

  function show() {
    clearTimeout(timer);
    if (!ready()) {
      timer = setTimeout(show, LONG);
      return;
    }
    let waits = false, begun = false;
    for (const house of houses) for (const [door, now] of house()) {
      if (door.flight) land(door, door.flight);
      if (!now && door.fault) settle(door);
      const behind = () => !!now && now.image !== door.given;
      if (now && behind() && !door.flight) {
        begin(door, now);
        begun ||= !!door.flight;
      }
      if (now && !door.flight && !behind()) shown();
      waits ||= !!door.listens || !!door.flight || behind();
    }
    for (const [holder, flight] of left) if (!flight || flight.ticket.done()) {
      left.delete(holder);
      closeSync(holder.file);
    }
    if (begun) flush();
    if (waits || left.size) timer = setTimeout(show, Math.min(LONG, Math.max(SOON, (clocks.wall() - moved) / 8)));
  }

  function soon() {
    clearTimeout(timer);
    timer = setTimeout(show, 0);
  }

  return { houses, leave, show, soon, close() { clearTimeout(timer); } };
};
