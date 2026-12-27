import { instruments, node, output, texture, ui, setting, string, read } from "@gemma/core";

const width = 266, height = 172, foot = 22, base = height - foot / 2;
const { amber, low, mint } = instruments;

export default node({
  name: "Video Input", accent: "#7fb7e8",
  description: "The picture of a camera, a screen or a window, live",
  tags: ["webcam", "camera", "screen", "window", "capture", "record", "share", "program", "device", "input", "video", "stream"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round">
    <rect x="1.6" y="5" width="10" height="8.6" rx="1.6"/><path d="m11.6 8.2 4.8-2.6v7.4l-4.8-2.6"/>
  </svg>`,
  settings: { device: setting(string(), "") },
  outputs: { image: output(texture(), "The live picture.") },
  execute({ device }) {
    if (!device) return null;
    const name = device.replaceAll("?", "%3F");
    if (name.startsWith("Screen#")) return { image: read(`screen:${name.slice(7)}`) };
    if (name.startsWith("Window#")) return { image: read(`window:${name.slice(7)}`) };
    return { image: read(`camera:${name}`) };
  },
  display({ error, outputs, config: { device } }) {
    const image = outputs.image;
    const panel = instruments.picturePanel(image, { width, height, foot, fault: device ? error : null, paint(p) {
      if (device) p.lamp(true, 16, base, 5, image ? mint : amber);
      if (image) p.text(instruments.extent(image), width - 10, base + 4, low, 11, "end");
    } });
    return [
      ui.ports(panel, { output: "image", at: (height - foot) / 2 / height }),
      instruments.springKeys([[ui.device("device", "camera"), device.replace(/^(Screen|Window)#.*/, "$1") || "Choose a device"]], { width }),
    ];
  },
});
