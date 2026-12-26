import { readFileSync } from "node:fs";
import { turn, type Report, type Source } from "./onnx-files.ts";
import { Net, install, missing, start } from "./onnx-runtime.ts";
import { convert, unzip } from "./onnx-tflite.ts";

export async function open(file: Source, report: Report) {
  if (missing([file]).length) {
    const release = await turn(() => report("Waiting its turn"));
    try {
      await install([file], report);
    } finally {
      release();
    }
  }
  report("Starting");
  start();
  return Object.fromEntries(Object.entries(unzip(new Uint8Array(readFileSync(file.file)))).filter(([name]) => name.endsWith(".tflite"))
    .map(([name, bytes]) => [name.slice(0, name.lastIndexOf(".")), new Net(convert(bytes))]));
}
