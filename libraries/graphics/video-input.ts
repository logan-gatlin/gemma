import { internal } from "@gemma/core/internal.ts";
import { type Picture, read, type Address } from "@gemma/core";
import { field, plate } from "@gemma/ui";
import { videoPanel } from "./video-panel.ts";

type Result = {
  /** The live picture. */
  image: Picture;
};

export default class VideoInput {
  static [internal] = { access: "camera" };
  static meta = {
    name: "Video Input",
    accent: "#7fb7e8",
    description: "The picture of a camera, a screen or a window, live",
    tags: ["webcam", "camera", "screen", "window", "capture", "record", "share", "program", "device", "input", "video", "stream"],
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round">
      <rect x="1.6" y="5" width="10" height="8.6" rx="1.6"/><path d="m11.6 8.2 4.8-2.6v7.4l-4.8-2.6"/>
    </svg>`,
  };

  constructor(public device: Address<"camera:"> | Address<"screen:"> | Address<"window:"> = "") {}

  execute(): Result | undefined {
    const image = this.device && read<Picture>(this.device);
    if (image) return { image };
  }

  display(_row: unknown, result?: Result) {
    const { image } = result ?? {};
    return plate(videoPanel(image, !!this.device).ports({ output: "image" }), field("device", { label: "" }));
  }
}
