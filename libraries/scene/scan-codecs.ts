import { openScan } from "./cloud-file.ts";
import { ksplat, spz } from "./splat-file.ts";
import { sog } from "./sog.ts";
import { survey } from "./survey.ts";

export const codecs = { ksplat, spz, sog, survey };
export const readCloud = (file: string, binary?: string) => openScan(file, () => codecs, binary);
