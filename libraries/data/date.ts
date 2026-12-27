import { input, node, number, optional, output, string, typeOf, union } from "@gemma/core";
import { canvas, plate, readout } from "@gemma/ui";

const months = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const days = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
const clock = String.raw`(?:[T,\s]+([01]?\d|2[0-3]):([0-5]\d)(?::([0-5]\d)(?:[.,]\d+)?)?)?\s*$`;
const plain = new RegExp(String.raw`^\s*(\d{4})-(\d{1,2})-(\d{1,2})${clock}`), dotted = new RegExp(String.raw`^\s*(\d{1,2})\.(\d{1,2})\.(\d{4})${clock}`);

function dateOf(value: string | number) {
  if (typeof value === "number") return new Date(Math.abs(value) < 1e11 ? value * 1000 : value);
  const [, a = "", month, b = "", ...time] = value.match(plain) ?? value.match(dotted) ?? [], [year, day] = a.length === 4 ? [a, b] : [b, a];
  const date = a ? new Date(Number(year), Number(month) - 1, Number(day), ...time.map(n => Number(n ?? 0))) : new Date(/\d{4}/.test(value) ? value : NaN);
  if (a ? date.getMonth() !== Number(month) - 1 : isNaN(date.getTime())) throw `“${value.slice(0, 40).toWellFormed()}” is no date. Write it like 2026-12-24 18:00.`;
  return date;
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

export default node({
  name: "Date",
  inputs: { date: input(optional(union(string(), number())), null, "The date to read, as text or seconds since 1970, instead of now.") },
  outputs: {
    weekday: output(string(), "The name of the day, such as Monday."),
    day: output(number(), "The day of the month, from 1 to 31."),
    month: output(number(), "The month, from 1 to 12."),
    monthName: output(string(), "The name of the month, such as March."),
    year: output(number(), "The year."),
    hour: output(number(), "The hour, from 0 to 23."),
    minute: output(number(), "The minute, from 0 to 59."),
    second: output(number(), "The second, from 0 to 59."),
    time: output(number(), "The whole date as one number, to add to and compare.", { label: "Seconds since 1970" }),
  },
  execute({ date }) {
    if (date === undefined) return partsOf(new Date());
    return date === null || date === "" ? null : partsOf(dateOf(date));
  },
  display({ date }, { weekday, day, monthName, year, hour, minute, second, time }) {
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
    const wired = typeOf("date") !== undefined;
    if (!wired) calendar.ports({ input: "date", at: leaf / 2 / height });
    keys.forEach((output, i) => calendar.ports({ output, at: (i + 0.5) / keys.length }));
    return plate(wired && readout(date).ports({ input: "date" }), calendar);
  },

  description: "The day and the time of day, now or of a date in a text",
  tags: ["today", "time", "now", "calendar", "day", "month", "timestamp", "year", "weekday", "hour", "minute", "clock", "real time", "countdown", "current time"],
  icon: `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M2.4 3.8h13.2v11.4H2.4zM2.4 7.4h13.2M6 2v3M12 2v3M6 11h2"/>
  </svg>`,
  accent: "#9bd3a6",
});
