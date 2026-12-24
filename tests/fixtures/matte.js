import { drawn, loose, trimap, unsure } from "../../libraries/graphics/matte-pixels.js";

const near = 30, far = 80;

function levels({ width, height, data }) {
  return Uint8Array.from({ length: width * height }, (_, i) => {
    const apart = Math.hypot(...[0, 1, 2].map(c => data[4 * i + c] - data[c]));
    return Math.min(1, Math.max(0, (apart - near) / (far - near))) * 255;
  });
}

export async function find(picture, gpu, report) {
  if (picture.height === 2) throw "This needs 6.5 GB of free memory, and 1.2 GB are left. Close other programs and try again";
  if (picture.height === 32) {
    report("Downloading", 312.4, 946.6);
    await Promise.withResolvers().promise;
  }
  return levels(picture);
}

export async function refine(picture, level, edge) {
  const fine = levels(picture), map = trimap(level, picture, edge, true);
  return map.map((level, i) => [unsure, loose, drawn].includes(level) ? fine[i] : level);
}
