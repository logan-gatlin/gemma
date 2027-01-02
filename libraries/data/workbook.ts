import { cellOf, escaped, table, tree, type Tag } from "./formats.ts";

const office = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const packageUri = "http://schemas.openxmlformats.org/package/2006";
const sheetUri = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const mime = "application/vnd.openxmlformats-officedocument.spreadsheetml";
const large = "This workbook is too large. Save a smaller sheet as CSV.";
const limit = 1_000_000, sheetSize = 128 << 20, otherSize = 16 << 20;
const column = (i: number): string => (i > 25 ? column(Math.floor(i / 26) - 1) : "") + String.fromCharCode(65 + i % 26);
const relationship = (type: string, target: string) => `<Relationships xmlns="${packageUri}/relationships"><Relationship Id="rId1" Type="${office}/${type}" Target="${target}"/></Relationships>`;

export async function workbook(value: unknown) {
  const rows = table(value);
  if (rows.length > limit) throw large;
  let count = 0, size = 256;
  const body = rows.map((row, i) => {
    if (row.length > 16384 || (count += row.length) > limit) throw large;
    const cells = row.map((cell: unknown, j: number) => {
      const at = column(j) + (i + 1);
      if (cell == null) return `<c r="${at}"/>`;
      if (typeof cell === "number" && Number.isFinite(cell)) return `<c r="${at}"><v>${cell}</v></c>`;
      if (typeof cell === "boolean") return `<c r="${at}" t="b"><v>${Number(cell)}</v></c>`;
      if (typeof cell !== "string") throw "Excel needs plain cells. Use JSON to keep nested data.";
      if (cell.length > 32767) throw "Excel can fit only 32,767 characters in a cell.";
      const text = escaped(cell);
      if ((size += Buffer.byteLength(text)) > sheetSize) throw large;
      return `<c r="${at}" t="inlineStr"><is><t xml:space="preserve">${text}</t></is></c>`;
    });
    if ((size += 24 + 40 * cells.length) > sheetSize) throw large;
    return `<row r="${i + 1}">${cells.join("")}</row>`;
  }).join("");
  if (Buffer.byteLength(body) + 256 > sheetSize) throw large;
  const bytes = await new Bun.Archive({
    "[Content_Types].xml": `<Types xmlns="${packageUri}/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="${mime}.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="${mime}.worksheet+xml"/></Types>`,
    "_rels/.rels": relationship("officeDocument", "xl/workbook.xml"),
    "xl/workbook.xml": `<workbook xmlns="${sheetUri}" xmlns:r="${office}"><sheets><sheet name="Data" sheetId="1" r:id="rId1"/></sheets></workbook>`,
    "xl/_rels/workbook.xml.rels": relationship("worksheet", "worksheets/sheet1.xml"),
    "xl/worksheets/sheet1.xml": `<worksheet xmlns="${sheetUri}"><sheetData>${body}</sheetData></worksheet>`,
  }, { format: "zip" }).bytes();
  if (bytes.byteLength > sheetSize) throw large;
  return bytes;
}

const attr = (tag: Tag, name: string) => tag.sides.find(([key]) => key === name)?.[1];
const textOf = (tag: Tag): string => tag.name === "t" ? tag.words : tag.kids.map(textOf).join("");

function check(data: Uint8Array) {
  const bytes = Buffer.from(data.buffer, data.byteOffset, data.byteLength);
  const end = bytes.lastIndexOf("PK\x05\x06");
  if (end < 0 || end + 22 > bytes.length) throw "This is not an Excel workbook.";
  const count = bytes.readUInt16LE(end + 10);
  if (count > 4096) throw large;
  let at = bytes.readUInt32LE(end + 16), total = 0;
  for (let i = 0; i < count; i++) {
    if (at + 46 > end || bytes.readUInt32LE(at) !== 0x02014b50) throw "This workbook is damaged.";
    total += bytes.readUInt32LE(at + 24);
    if (total > sheetSize + 2 * otherSize) throw large;
    at += 46 + bytes.readUInt16LE(at + 28) + bytes.readUInt16LE(at + 30) + bytes.readUInt16LE(at + 32);
  }
}

export async function spreadsheet(data: Uint8Array) {
  const { Archive } = Bun;
  check(data);
  const book = new Archive(data);
  const part = async (path: string, take?: Parameters<typeof tree>[1]) => {
    const file = (await book.files(path)).get(path);
    if (!file) return;
    if (file.size > (take ? sheetSize : otherSize)) throw large;
    return tree(await file.text(), take);
  };
  const sheets = (await part("xl/workbook.xml"))?.kids.find(tag => tag.name === "sheets")?.kids;
  if (!sheets?.length) throw "This workbook contains no sheets.";
  const id = attr(sheets[0], "r:id");
  const links = (await part("xl/_rels/workbook.xml.rels"))?.kids;
  const link = links?.find(tag => attr(tag, "Id") === id);
  const target = link && attr(link, "Target");
  const path = target?.startsWith("/") ? target.slice(1) : "xl/" + target;
  if (!/^xl\/worksheets\/[\w.-]+\.xml$/.test(path)) throw "The first page of this workbook is not a worksheet.";
  const strings: string[] = [], result: string[] = [];
  await part("xl/sharedStrings.xml", { tag: "si", parent: "sst", read(item) {
    if (strings.length >= limit) throw large;
    strings.push(textOf(item));
  } });
  let count = 0, size = 0;
  const sheet = await part(path, { tag: "row", parent: "sheetData", read(row) {
    const index = Number(attr(row, "r") ?? result.length + 1);
    if (!Number.isSafeInteger(index) || index <= result.length) throw "The worksheet has invalid row numbers.";
    if (index > limit) throw large;
    while (result.length < index - 1) result.push('""');
    const cells: string[] = [];
    for (const cell of row.kids) {
      if (cell.name !== "c") continue;
      const name = attr(cell, "r")?.match(/^[A-Z]+/)?.[0];
      const col = name ? [...name].reduce((n, c) => n * 26 + c.charCodeAt(0) - 64, 0) - 1 : cells.length;
      if (col < 0 || col >= 16384 || count + col >= limit) throw large;
      const value = cell.kids.find(tag => tag.name === "v")?.words ?? "";
      const type = attr(cell, "t");
      const words = type === "inlineStr" ? textOf(cell) : type === "s" ? strings[Number(value)] ?? "" : type === "b" ? String(value === "1") : value;
      const field = cellOf(words);
      if ((size += field.length + 1) > sheetSize) throw large;
      cells[col] = field;
    }
    count += cells.length;
    result.push(cells.join("\t") || '""');
  } });
  if (!sheet?.kids.some(tag => tag.name === "sheetData")) throw "This workbook is missing its first sheet.";
  return result.join("\n");
}
