import { write, type Picture, type Address } from "@gemma/core";
import { sendLamp } from "@gemma/core/internal.ts";
import { field, plate, row } from "@gemma/ui";
import { videoPanel } from "./video-panel.ts";

type Row = {
  /** The picture to show. */
  image: Picture | undefined;
  /** The name other programs see in their list of cameras. */
  name: Address<"camera:", "save">;
  /** Shows the picture to other programs while this is on. */
  on: boolean;
};

export default class VirtualWebcam {
  static meta = {
    name: "Virtual Webcam",
    description: "Show a picture to other programs as a webcam",
    tags: ["virtual camera", "send video", "video output", "camera", "output", "obs", "share", "record", "browser", "video call", "meeting", "stream", "syphon", "spout", "program"],
    accent: "#b7c4ff",
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <circle cx="9" cy="7" r="5.4" fill="currentColor" fill-opacity=".35"/><circle cx="9" cy="7" r="1.7"/><path d="M9 12.4V16M5 16H13"/>
    </svg>`,
  };
  name: Address<"camera:", "save"> = "camera:Gemma";
  on = false;

  private active?: string;

  execute({ image, name, on }: Row) {
    if (this.active && this.active !== name) write(this.active, null);
    if (name) write(name, on && image ? image : null);
    this.active = on ? name : undefined;
  }

  display({ image }: Partial<Row>) {
    return plate(videoPanel(image).ports({ input: "image" }), field("name"), row(field("on"), sendLamp()));
  }
}
