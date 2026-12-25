import { glance, input, instruments, mediaError, output, texture, ui } from "@gemma/core";

const steps = 32;

function count({ data }) {
  const counts = Array(steps).fill(0);
  for (const level of data) counts[Math.floor((level * steps) / 256)]++;
  return counts;
}

export default {
  name: "Shades",
  description: "How much of a picture is dark and how much is bright",
  accent: "#6db8ff",
  inputs: { image: input(texture(), null, "The picture to look at.") },
  outputs: { image: output(texture(), "The same picture.") },
  execute({ inputs: { image } }) {
    return image && { image };
  },
  display({ ports }) {
    const image = ports.image.value;
    const small = image && mediaError(image) === null ? glance(image, "r8") : null;
    const screen = instruments.screen(110, ({ draw, note, width, height }) => {
      if (!small) return note("—");
      const counts = count(small), most = Math.max(...counts), room = (width - 20) / steps;
      counts.forEach((many, i) => {
        const tall = (many / most) * (height - 20);
        draw.rect(10 + i * room, height - 10 - tall, room - 1, tall, { fill: "#78edcb" });
      });
    });
    return [ui.ports(screen, { input: "image", output: "image" })];
  },
};
