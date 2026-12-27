import { address, boolean, input, node, texture, write } from "@gemma/core";
import { sendLamp } from "@gemma/core/internal.ts";
import { field, plate, row } from "@gemma/ui";
import { videoPanel } from "./video-panel.ts";

export default node({
  name: "Virtual Webcam",
  description: "Show a picture to other programs as a webcam",
  tags: ["virtual camera", "send video", "video output", "camera", "output", "obs", "share", "record", "browser", "video call", "meeting", "stream", "syphon", "spout", "program"],
  accent: "#b7c4ff",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <circle cx="9" cy="7" r="5.4" fill="currentColor" fill-opacity=".35"/><circle cx="9" cy="7" r="1.7"/><path d="M9 12.4V16M5 16H13"/>
  </svg>`,
  inputs: {
    image: input(texture(), null, "The picture to show."),
    name: input(address("camera:", { save: true }), "camera:Gemma", "The name other programs see in their list of cameras."),
    on: input(boolean(), false, "Shows the picture to other programs while this is on."),
  },
  outputs: {},
  execute({ image, name, on }, last) {
    if (last.on && last.name && last.name !== name) write(last.name, null);
    if (name) write(name, on ? image : null);
    return {};
  },
  display({ image }) {
    return plate(videoPanel(image).ports({ input: "image" }), field("name"), row(field("on", { label: "" }), sendLamp()));
  },
});
