import type { FileWriter } from "@gemma/core/internal.ts";
import { workbook } from "./workbook.ts";
import { written } from "./formats.ts";

const write: FileWriter<unknown> = async (ending, value) => ({ bytes: ending === "xlsx" ? await workbook(value) : written(ending, value) });
export default write;
