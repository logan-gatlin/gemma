import { signal, warn, type Address, type Picture } from "@gemma/core";
import { busy, fileName, texture, watchFile } from "@gemma/core/internal.ts";
import { field, plate } from "@gemma/ui";
import { videoPanel } from "./video-panel.ts";
import { readImage } from "./image-file.ts";
import { fromRecord } from "./pass.ts";

type Row = {
  /** The path of the picture. */
  file: Address<"image/*">;
};

type Result = {
  /** The picture in the file. */
  image: Picture;
};

export default class Image {
  static meta = {
    name: "Image",
    description: "A picture from a file, such as a JPEG, PNG or EXR",
    tags: ["picture", "jpeg", "open", "png", "webp", "gif", "bmp", "hdr", "photo", "exr", "hdri", "openexr", "import", "file", "radiance", "16 bit", "texture", "load"],
    icon: `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round">
      <rect x="2" y="3" width="14" height="12" rx="1.6"/><path d="m2.6 13.4 4-4.6 3 3.2 2.2-2 3.6 3.6"/><circle cx="11.8" cy="6.6" r="1" fill="currentColor"/>
    </svg>`,
    accent: "#7fb7e8",
  };
  file: Address<"image/*"> = "";

  private peak?: number;
  private jpeg = false;

  async execute({ file }: Row): Promise<Result | undefined> {
    if (!file.trim()) return;
    const { brightest = 1, clipped, cameraJpeg, ...source } = await readImage(watchFile(fileName(file)), signal(), file.trim());
    if (clipped) warn("This picture has light beyond 65,504. Gemma clipped it to fit.");
    this.jpeg = !!cameraJpeg;
    this.peak = brightest > 1 ? brightest : undefined;
    return { image: fromRecord(texture(), source) };
  }

  display(_row: Partial<Row>, result?: Result) {
    const image = result?.image;
    const brightest = image && this.peak;
    const above = brightest && !busy() ? `Up to ${brightest < 10 ? brightest.toFixed(1) : Math.round(brightest)} × white` : undefined;
    return plate(videoPanel(image, busy() ? "Loading…" : image && this.jpeg ? "Camera JPEG · no RAW" : above).ports({ output: "image" }), field("file"));
  }
}
