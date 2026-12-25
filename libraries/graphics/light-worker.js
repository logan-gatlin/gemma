import { readDeepPng } from "./deep-png.js";
import { readExr } from "./open-exr.js";
import { readRadiance } from "./radiance.js";

const readers = { hdr: readRadiance, exr: readExr, png: readDeepPng };

function brightestOf({ buffer }) {
  const words = new Uint16Array(buffer);
  let most = 0;
  for (let i = 0; i < words.length; i += 4) for (let k = i; k < i + 3; k++) if (words[k] < 0x8000 && words[k] > most) most = words[k];
  return new Float16Array(Uint16Array.of(most).buffer)[0];
}

function read({ kind, bytes, megapixels }) {
  try {
    const picture = readers[kind](Buffer.from(bytes.buffer, bytes.byteOffset, bytes.byteLength), (width, height) => {
      if (!(width > 0 && height > 0)) throw "This picture is damaged";
      if (width * height > megapixels * 1e6) throw `This picture has more than ${megapixels} megapixels`;
    });
    return { ...picture, brightest: brightestOf(picture.data) };
  } catch (error) {
    return { fault: typeof error === "string" ? error : "This picture is damaged" };
  }
}

function listen(port) {
  port.onmessage = ({ data }) => {
    if (data.port) return listen(data.port);
    const answer = read(data);
    port.postMessage({ id: data.id, ...answer }, answer.data ? [answer.data.buffer] : []);
  };
}
listen(self);
