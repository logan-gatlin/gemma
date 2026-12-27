import type { Picture } from "@gemma/core";
import { canvas } from "@gemma/ui";
import { extent } from "./size.ts";

const width = 266, height = 164;

export function videoPanel(image: Picture | null | undefined, selected?: boolean) {
  return canvas(width, height, p => {
    p.rect(0, 0, width, height, "glass");
    p.show(image, 5, 5, width - 10, image ? height - 26 : height - 10);
    if (selected) p.show(true, 6, height - 23, 20, 18, { color: image ? "cable" : "hand" });
    if (image) p.show(extent(image), 10, height - 21, width - 20, 17, { align: "end", size: 12, color: "quiet" });
  });
}
