import { webgpu } from "./gpu.js";
import { host } from "./host.js";

const base = new URL("../../engine/", import.meta.url), pen = new OffscreenCanvas(1, 1).getContext("2d");

function get(place, type) {
  const ask = new XMLHttpRequest();
  ask.open("GET", new URL(place, base), false);
  if (type) ask.responseType = type;
  postMessage(true);
  try {
    ask.send();
    return ask.status === 200 ? ask.response : null;
  } catch { return null; } finally { postMessage(false); }
}

function width(text, title) {
  pen.font = title ? "700 16px 'Noto Sans'" : "400 10.5px 'Adwaita Sans'";
  return Math.ceil(pen.measureText(text).width);
}

const faces = [["Noto Sans", "../../fonts/noto-bold.woff2", "700"], ["Adwaita Sans", "../fonts/adwaita.woff2", "400"]].map(async ([name, file, weight]) => {
  self.fonts.add(await new FontFace(name, `url(${new URL(file, import.meta.url)})`, { weight }).load());
});
let calls;
const ready = (async () => {
  new Function("");
  const made = host({ get, width, webgpu });
  await Promise.all([made.start(get("gemma.wasm", "arraybuffer")), ...faces]);
  ({ calls } = made);
  return made.endless;
})();

onmessage = async ({ data: [number, name, ...given] }) => {
  try {
    await ready;
    postMessage([number, true, await calls[name](...given)]);
  } catch (error) {
    postMessage([number, false, error?.message ?? String(error)]);
  }
};
ready.then(endless => postMessage([0, true, { endless }]), error => postMessage([0, false, error?.message ?? String(error)]));
