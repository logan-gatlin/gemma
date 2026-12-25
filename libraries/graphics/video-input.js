import { instruments, output, texture, ui } from "@gemma/core";
import { develop } from "./develop.js";

const width = 266, height = 172, foot = 22, base = height - foot / 2;
const { amber, low, mint } = instruments;

export default {
  name: "Video Input", accent: "#7fb7e8",
  description: "The picture of a camera, a screen or a window, live",
  tags: ["camera", "webcam", "screen", "window", "capture", "record", "share", "program", "device", "input", "video", "stream"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round">
    <rect x="1.6" y="5" width="10" height="8.6" rx="1.6"/><path d="m11.6 8.2 4.8-2.6v7.4l-4.8-2.6"/>
  </svg>`,
  config: { device: "" },
  outputs: { image: output(texture(), "The live picture.") },
  execute({ config: { device }, openLive }) {
    const live = device && openLive(device);
    return live ? { image: develop(live, live.picture) } : null;
  },
  display({ error, output, config: { device } }) {
    const image = output("image");
    const panel = instruments.picturePanel(image, { width, height, foot, fault: device ? error : null, paint(p) {
      if (device) p.lamp(16, base, true, 5, image ? mint : amber);
      if (image) p.text(width - 10, base + 4, instruments.extent(image), low, 11, "end");
    } });
    return [
      ui.ports(panel, { output: "image", at: (height - foot) / 2 / height }),
      instruments.springKeys([[ui.device("device", "camera"), device.replace(/^(Screen|Window)#.*/, "$1") || "Choose a device"]], { width }),
    ];
  },
};
