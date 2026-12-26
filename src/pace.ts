export default (wall: () => number) => {
  "use strict";
  const SPAN = 1000, FEWEST = 4, AWAY = 2000;
  let last: number | null = null, tick: number | null = null, gaps: number[] = [], news: number | null = null;

  function rest() {
    last = null;
    gaps = [];
  }

  function shown(now: number) {
    if (now === tick) return;
    tick = now;
    const at = wall(), gap = last === null ? Infinity : at - last;
    if (gap > AWAY) rest(); else gaps.push(gap);
    last = at;
    const sum = gaps.reduce((sum, gap) => sum + gap, 0);
    if (sum < SPAN || gaps.length < FEWEST) return;
    news = Math.round((gaps.length - 1) * 1000 / (sum - Math.max(...gaps)));
    gaps = [];
  }

  function told(): (readonly [name: string, value: number, kind: null])[] {
    const rate = news;
    news = null;
    return rate === null ? [] : [["Frame rate", rate, null]];
  }

  return { rest, shown, told };
};
