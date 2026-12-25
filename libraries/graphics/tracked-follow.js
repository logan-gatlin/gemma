const { abs, hypot, max, min, PI } = Math;
const calm = 0.05, lively = 80, change = 1;
const hold = 0.2, memory = 1, often = 0.1, seldom = 0.3, polish = 2, sure = 0.5;

export const nothing = Object.freeze({ sought: null, open: false, all: [] });

const share = (cutoff, seconds) => 1 / (1 + 1 / (2 * PI * cutoff * seconds));

function steadied(places, old, size, seconds) {
  if (!(seconds > 0)) return { places, speeds: places.map(place => place.map(() => 0)) };
  const turning = share(change, seconds), speeds = places.map((place, i) => place.map((n, axis) => {
    const speed = old.speeds[i][axis];
    return speed + turning * ((n - old.places[i][axis]) / (size * seconds) - speed);
  }));
  return { speeds, places: places.map((place, i) => place.map((n, axis) => {
    const from = old.places[i][axis];
    return from + share(calm + lively * abs(speeds[i][axis]), seconds) * (n - from);
  })) };
}

const apart = (a, b) => a.reduce((sum, [x, y], i) => sum + hypot(x - b[i][0], y - b[i][1]), 0) / a.length;

export function follow({ sought, open: waiting, all: known }, { view, fresh, now, most, thorough }, { search, study, next, mend }) {
  const all = known.slice(0, most).map(one => one && !one.there && now - one.seen > memory ? null : one), there = () => all.filter(one => one?.there);
  const twins = (found, others) => others.some(one => one?.there && apart(found.places, one.places) < found.box.size / 8);

  function step(box) {
    const found = study(view, box);
    return found.sure < sure ? null : { ...found, box: next(found.places) };
  }

  function keep(i, { places, ...found }, old) {
    all[i] = { ...found, ...all[i] && mend(found, all[i]), ...steadied(places, old, found.box.size, old ? now - old.seen : 0), seen: now, there: true };
  }

  if (fresh) all.forEach((one, i) => {
    if (!one?.there) return;
    const found = step(one.box);
    if (found && twins(found, all.slice(0, i))) all[i] = null;
    else if (found) keep(i, found, one);
    else all[i] = { ...one, there: false };
  });
  const lost = all.some(one => one && !one.there), wait = thorough || lost || sought === null ? 0 : there().length ? seldom : often;
  const open = (fresh || waiting) && there().length < most;
  if (!open || wait && now - sought < wait) return { sought, open, all };

  for (const start of search(view)) {
    if (there().length === most) break;
    if (there().some(({ box }) => hypot(box.x - start.x, box.y - start.y) < max(box.size, start.size) / 4)) continue;
    let found = step(start);
    for (let i = 0; found && i < polish; i++) found = step(found.box);
    if (!found || twins(found, all)) continue;
    const far = all.map(one => one && !one.there ? apart(found.places, one.places) / found.box.size : Infinity), near = far.indexOf(min(...far));
    const free = Array.from({ length: most }, (_, i) => i).find(i => !all[i]), place = far[near] < 1 ? near : free ?? near;
    while (all.length < place) all.push(null);
    keep(place, found, far[place] < 0.5 ? all[place] : undefined);
  }
  return { sought: now, open: false, all };
}

export function visible({ all }, now) {
  const seen = all.map(one => one && (one.there || now - one.seen <= hold) ? one : null);
  return seen.slice(0, 1 + seen.findLastIndex(Boolean));
}
