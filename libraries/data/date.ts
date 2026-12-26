import { filled, gp, input, instruments, node, number, output, string, ui, union } from "@gemma/core";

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
const width = 236, row = instruments.jack, height = keys.length * row, middle = width / 2, leaf = 5 * row - 5, band = row - 5, watch = leaf + 10;

const calendar = (known: ReturnType<typeof partsOf> | null) => instruments.face(width, height, p => {
  const { draw } = p, { mint, dim, ink, legend } = instruments;
  for (const [i, drop] of [6, 3, 0].entries()) draw.rect(i, 3 + drop, width - 2 * i, leaf - 9, { radius: 4, fill: "#e4ddc8", stroke: "#b9b19a", strokeWidth: 0.6, ...(i === 0 && { shadow: p.cast(1.6) }) });
  draw.rect(2, 3, width - 4, leaf - 9, { radius: 4, fill: gp.linear("#fdfbf0", "#efe9d6") });
  draw.rect(2, 3, width - 4, band, { radius: 4, fill: gp.linear("#d5594b", "#b23f33") });
  draw.rect(2, band - 2, width - 4, 5, { fill: "#b23f33" });
  for (const x of [40, width - 40]) p.rod(x, -1, x, 11, 5);
  p.text(known?.weekday ?? "—", middle, 0.5 * row + 8, "#fff6ee", 19, "middle", width - 24);
  p.text(known?.day ?? "—", middle, 2 * row + (known ? 43 : 15), known ? ink : "#a9a28e", known ? 112 : 42, "middle", width - 16);
  if (known) {
    p.text(known.monthName, middle, 3.5 * row + 11, ink, 28, "middle", width - 24);
    p.text(known.year, middle, 4.5 * row + 3, legend, 19, "middle", width - 24);
  }
  p.well(0, watch, width, height - watch);
  if (!known) return p.text("—", middle, (watch + height) / 2 + 15, dim, 42, "middle");
  p.text(`${two(known.hour)}:${two(known.minute)}`, middle, 6.4 * row + 29, mint, 80, "middle", width - 16);
  p.text(two(known.second), middle, 8.1 * row + 16, mint, 44, "middle");
});

export default node({
  name: "Date",
  inputs: { date: input(union(string(), number()), null, "The date to read, as text or seconds since 1970, instead of now.", { role: "override" }) },
  outputs: {
    weekday: output(string(), "The name of the day, such as Monday."),
    day: output(number(), "The day of the month, from 1 to 31."),
    month: output(number(), "The month, from 1 to 12."),
    monthName: output(string(), "The name of the month, such as March."),
    year: output(number(), "The year."),
    hour: output(number(), "The hour, from 0 to 23."),
    minute: output(number(), "The minute, from 0 to 59."),
    second: output(number(), "The second, from 0 to 59."),
    time: output(number(), "The whole date as one number, to add to and compare."),
  },
  labels: { outputs: { time: "Seconds since 1970" } },
  execute({ inputs: { date }, connected, realTime }) {
    if (!connected.includes("date")) return partsOf(new Date(realTime()));
    return date === null || date === "" ? null : partsOf(dateOf(date));
  },
  display({ outputs }) {
    return [instruments.mount(ui.fixed(width, height, calendar(filled(outputs) ? outputs : null)), { date: leaf / 2 }, Object.fromEntries(keys.map((key, i) => [key, (i + 0.5) * row])))];
  },

  description: "The day and the time of day, now or of a date in a text",
  tags: ["today", "time", "now", "calendar", "day", "month", "timestamp", "year", "weekday", "hour", "minute", "clock", "real time", "countdown", "current time"],
  icon: `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M2.4 3.8h13.2v11.4H2.4zM2.4 7.4h13.2M6 2v3M12 2v3M6 11h2"/>
  </svg>`,
  accent: "#9bd3a6",
});
