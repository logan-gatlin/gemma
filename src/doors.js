export default (api) => {
  "use strict";
  const { clocks, trace, ready, news, enlist, flush } = api;
  const { closeSync } = process.getBuiltinModule("node:fs");
  const SOON = 2, LONG = 64;
  const houses = [], left = new Map();
  let timer, moved = 0;

  function settle(door, image, fault = null) {
    if (door.fault !== fault) news();
    Object.assign(door, { given: image, fault, made: null });
    moved = clocks.wall();
  }

  function attempt(door, image, run) {
    try {
      run();
    } catch (error) {
      if (!error?.passing) settle(door, image, trace(error));
    }
  }

  function land(door) {
    const { flight } = door, { image, ticket, done } = flight;
    if (!ticket.done()) return;
    door.flight = null;
    attempt(door, image, () => { if (ticket.take(false) && done()) settle(door, image); });
  }

  function begin(door, { image, fit }) {
    const spot = door.take(image);
    if (!spot) return;
    if (!image) {
      spot.black();
      return settle(door, image);
    }
    const { width, height } = door;
    attempt(door, image, () => {
      if (door.made?.image !== image) {
        door.made = { image, remote: fit(image, [width, height]) };
        enlist(door.made.remote.desk);
      }
      const ticket = door.made.remote.glance(width, height, false, { format: "rgbx8", place: () => spot.place });
      if (ticket) door.flight = { image, ticket, done: spot.done };
    });
  }

  function leave(holder, flight) {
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
      if (door.flight) land(door);
      if (!now && door.fault) settle(door);
      const behind = () => now && now.image !== door.given;
      if (behind() && !door.flight) {
        begin(door, now);
        begun ||= !!door.flight;
      }
      waits ||= door.listens || !!door.flight || behind();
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

  return { houses, leave, show, soon };
};
