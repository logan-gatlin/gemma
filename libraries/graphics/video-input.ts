import { address, node, output, type Picture, read, setting, texture, union } from "@gemma/core";
import { field, plate } from "@gemma/ui";
import { videoPanel } from "./video-panel.ts";

export default node({
  name: "Video Input", accent: "#7fb7e8",
  description: "The picture of a camera, a screen or a window, live",
  tags: ["webcam", "camera", "screen", "window", "capture", "record", "share", "program", "device", "input", "video", "stream"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round">
    <rect x="1.6" y="5" width="10" height="8.6" rx="1.6"/><path d="m11.6 8.2 4.8-2.6v7.4l-4.8-2.6"/>
  </svg>`,
  settings: { device: setting(union(address("camera:"), address("screen:"), address("window:")), "") },
  outputs: { image: output(texture(), "The live picture.") },
  execute: ({ device }) => device ? { image: read<Picture>(device) } : null,
  display({ device }, { image }) {
    return plate(videoPanel(image, !!device).ports({ output: "image" }), field("device", { label: "" }));
  },
});
