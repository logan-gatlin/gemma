import { boolean, input, instruments, node, string, texture, ui, write } from "@gemma/core";

const camera = (name?: string | null) => `camera:${(name?.trim() || "Gemma").replaceAll("?", "%3F")}`;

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
    name: input(string(), "Gemma", "The name other programs see in their list of cameras."),
    on: input(boolean(), false, "Shows the picture to other programs while this is on."),
  },
  outputs: {},
  execute({ image, name, on }, last) {
    const address = camera(name);
    if (last.on && camera(last.name) !== address) write(camera(last.name), null);
    write(address, on ? image : null);
    return {};
  },
  display({ ports: { image }, error }) {
    return [
      ui.ports(instruments.picturePanel(image.value, { sized: true, fault: image.value ? error || instruments.faultOf(image.value) : null }), { input: "image" }),
      ui.textLine("name"),
      ui.row([ui.select("on"), instruments.sendLamp()]),
    ];
  },
});
