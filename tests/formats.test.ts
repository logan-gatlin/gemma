import { expect, test } from "bun:test";
import { read, written } from "../libraries/data/formats.ts";
import svg from "../libraries/data/write-svg.ts";
import { spreadsheet, workbook } from "../libraries/data/workbook.ts";

const rows = [{ name: "red\t&\n\"1\"", value: 1.25, ready: true }, { name: "blue", value: 5, ready: false }];
for (const ending of ["csv", "tsv", "xml", "yaml", "toml", "json", "xlsx"]) test(ending, async () => {
  const value = ending === "toml" ? { rows } : rows;
  const text = ending === "xlsx" ? await spreadsheet(await workbook(value)) : written(ending, value);
  expect(read(text, "Auto", "Auto")).toEqual(value);
});

test("lines", () => {
  const lines = ["one", "", "three", ""];
  expect(read(written("txt", lines), "Lines", "Auto")).toEqual(lines);
});


test("a path becomes a standalone drawing", async () => {
  const path = { contours: [{ closed: false, knots: [[0, 0, 0, 0, 0, 0], [10, 10, 0, 0, 0, 0]] as const }] };
  const { bytes } = await svg("svg", path, "line.svg");
  expect(bytes).toMatch(/^<svg [^>]*viewBox="0 0 [^"]+">.*<path .*<\/svg>$/);
});

test("a sparse worksheet keeps the row and column numbers", async () => {
  const parts = await new Bun.Archive(await workbook([[1], [4]])).files(), name = "xl/worksheets/sheet1.xml";
  const sheet = (await parts.get(name)!.text()).replace('row r="2"', 'row r="4"').replace('r="A2"', 'r="C4"');
  const file = await new Bun.Archive({ ...Object.fromEntries(parts), [name]: sheet }, { format: "zip" }).bytes();
  const text = await spreadsheet(file);
  expect(text).toBe('1\n""\n""\n\t\t4');
  expect(read(text, "CSV", "None")).toHaveLength(4);
});

test("ambiguous column headings, file endings and unusual YAML keys", () => {
  for (const key of ["A: B", "A=B"]) {
    const sheet = key + ",C\n1,2";
    expect(read(sheet, "Auto", "Auto")).toEqual([{ [key]: 1, C: 2 }]);
    expect(read(key + "\n1", "Auto", "Auto")).toEqual(read(key + "\n1", "CSV", "Auto"));
  }
  const value = { "tea & cake 🥧": [1, 2] };
  expect(read(written("yaml", value), "Auto", "Auto")).toEqual(value);
  expect(read("A: B,C", "Auto", "Auto", "a.YML")).toEqual({ A: "B,C" });
  expect(read("a = [1, 2]", "Auto", "Auto", "a.toml")).toEqual({ a: [1, 2] });
});
