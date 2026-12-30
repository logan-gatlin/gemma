import { all } from "@gemma/core";
import { exampleTime, plugged } from "@gemma/core/internal.ts";
import { canvas, plate, readout } from "@gemma/ui";

const months = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const days = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
const clock = String.raw`(?:[T,\s]+([01]?\d|2[0-3]):([0-5]\d)(?::([0-5]\d)(?:[.,]\d+)?)?)?\s*$`;
const plain = new RegExp(String.raw`^\s*(\d{4})-(\d{1,2})-(\d{1,2})${clock}`), dotted = new RegExp(String.raw`^\s*(\d{1,2})\.(\d{1,2})\.(\d{4})${clock}`);

const monthLengths = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];

function valid(year: number, month: number, day: number) {
  const leap = month === 2 && year % 4 === 0 && (year % 100 !== 0 || year % 400 === 0);
  return day > 0 && day <= (leap ? 29 : monthLengths[month - 1]);
}

function calendar(text: string) {
  const first = /^\s*(\d{4})[-./](\d{1,2})[-./](\d{1,2})/.exec(text);
  if (first) return valid(+first[1], +first[2], +first[3]);
  const last = /^\s*(\d{1,2})([-./])(\d{1,2})\2(\d{4})/.exec(text);
  if (last) return last[2] === "." ? valid(+last[4], +last[3], +last[1]) : valid(+last[4], +last[1], +last[3]);
  return /\d{4}/.test(text);
}

function dateOf(value: string | number) {
  if (typeof value === "number") return new Date(Math.floor(value) * 1000);
  const iso = /^\d{4}-\d\d-\d\d(?:[T ][\d:.]+)?(?:Z|[+-]\d\d:?\d\d)$/i.test(value);
  const local = !iso && (value.match(plain) ?? value.match(dotted));
  if (local) {
    const [, a, month, b, hour = 0, minute = 0, second = 0] = local, [year, day] = a.length === 4 ? [a, b] : [b, a];
    if (valid(+year, +month, +day)) {
      const date = new Date(0);
      date.setFullYear(+year, +month - 1, +day);
      date.setHours(+hour, +minute, +second, 0);
      if (date.getDate() === +day && date.getHours() === +hour) return date;
    }
  } else if (iso ? valid(+value.slice(0, 4), +value.slice(5, 7), +value.slice(8, 10)) : calendar(value)) {
    const date = new Date(value);
    if (!isNaN(date.getTime())) return date;
  }
  throw `“${value.slice(0, 40).toWellFormed()}” is no date. Write it like 2026-12-24 18:00.`;
}

function partsOf(date: Date) {
  if (isNaN(date.getTime())) throw "This number is no date. A date is a number of seconds since 1970.";
  return {
    weekday: days[date.getDay()], day: date.getDate(), month: date.getMonth() + 1, monthName: months[date.getMonth()], year: date.getFullYear(),
    hour: date.getHours(), minute: date.getMinutes(), second: date.getSeconds(), time: Math.floor(date.getTime() / 1000),
  };
}

const two = (n: number) => String(n).padStart(2, "0");
const keys = ["weekday", "day", "month", "monthName", "year", "hour", "minute", "second", "time"];
const width = 236, row = 47, height = keys.length * row, leaf = 5 * row - 5, watch = leaf + 10;

type Row = {
  /** The date to read, as text or seconds since 1970, instead of now. */
  date?: string | number | null;
};

type Result = {
  /** The name of the day, such as Monday. */
  weekday: string | null;
  /** The day of the month, from 1 to 31. */
  day: number | null;
  /** The month, from 1 to 12. */
  month: number | null;
  /** The name of the month, such as March. */
  monthName: string | null;
  /** The year. */
  year: number | null;
  /** The hour, from 0 to 23. */
  hour: number | null;
  /** The minute, from 0 to 59. */
  minute: number | null;
  /** The second, from 0 to 59. */
  second: number | null;
  /** The whole date as one number, to add to and compare. @label Seconds since 1970 */
  time: number | null;
};

export default class Calendar {
  static meta = {
    name: "Date",
    description: "The day and the time of day, now or of a date in a text",
    tags: ["today", "time", "now", "calendar", "day", "month", "timestamp", "year", "weekday", "hour", "minute", "clock", "real time", "countdown", "current time"],
    icon: `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path d="M2.4 3.8h13.2v11.4H2.4zM2.4 7.4h13.2M6 2v3M12 2v3M6 11h2"/>
    </svg>`,
    accent: "#9bd3a6",
  };

  execute(given: readonly Row[]): Result[] {
    return given.map(({ date }) => {
      if (date === undefined) return partsOf(new Date(exampleTime() ?? Date.now()));
      return date === null || date === "" ? { weekday: null, day: null, month: null, monthName: null, year: null, hour: null, minute: null, second: null, time: null } : partsOf(dateOf(date));
    });
  }

  display({ date }: Row) {
    const view = all<Calendar>(), { weekday, day, monthName, year, hour, minute, second, time } = view.outputs[view.index] ?? {};
    const calendar = canvas(width, height, p => {
      for (const i of [0, 1, 2]) p.rect(i, 9 - i * 3, width - 2 * i, leaf - 9, {
        radius: 4, fill: i === 2 ? ["#fdfbf0", "#efe9d6"] : "#e4ddc8", stroke: "#b9b19a", lift: 1,
      });
      p.rect(2, 3, width - 4, row - 5, { radius: 4, fill: ["#d5594b", "#b23f33"] });
      for (const x of [40, width - 40]) p.path([[x, 1], [x, 11]], { stroke: "steel", width: 5 });
      p.show(weekday, 4, 3, width - 8, row - 5, { color: "#fff6ee", size: 19 });
      p.show(day == null ? "—" : String(day), 4, row, width - 8, row * 2, { size: day ? 108 : 42, color: day ? "bright" : "faint" });
      if (monthName) p.show(monthName, 4, 3 * row, width - 8, row, { size: 28 });
      if (year != null) p.show(String(year), 4, 4 * row, width - 8, row - 10, { size: 19, color: "quiet" });
      p.rect(0, watch, width, height - watch, "glass");
      if (hour == null || minute == null || second == null) return p.show(null, 0, watch, width, height - watch);
      p.show(`${two(hour)}:${two(minute)}`, 4, watch, width - 8, 86, { size: 74, color: "cable" });
      p.show(two(second), 4, 7 * row, width - 8, row, { size: 40, color: "cable" });
      p.show(String(time), 4, 8 * row, width - 8, row, { size: 17, color: "quiet" });
    });
    calendar.ports({ input: "date", at: leaf / 2 / height });
    keys.forEach((output, i) => calendar.ports({ output, at: (i + 0.5) / keys.length }));
    return plate(calendar, plugged("date") && readout(date));
  }
}
