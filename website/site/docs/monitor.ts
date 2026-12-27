import type { Desk } from "./engine/desk.js";

export interface Size { width: number; height: number }
export interface Picture extends Size { wide: number; bytes: Uint8Array<ArrayBuffer> }
const MOST = 1920;

export class Monitor {
  declare of: Desk;
  declare id: string;
  declare root: HTMLElement;
  declare canvas: HTMLCanvasElement;
  declare pen: CanvasRenderingContext2D;
  declare before: Element | null;
  declare watch: ResizeObserver;
  declare over: () => void;
  declare sized: (size: Size) => void;
  declare width?: number;
  declare height?: number;
  declare closed?: boolean;
  constructor(title: string, sized: (size: Size) => void, over: () => void) {
    Object.assign(this, { over, sized });
    this.root = Object.assign(document.createElement("div"), { className: "monitor", tabIndex: -1 });
    this.root.setAttribute("role", "dialog");
    this.root.setAttribute("aria-label", title);
    this.canvas = this.root.appendChild(document.createElement("canvas"));
    this.pen = this.canvas.getContext("2d", { alpha: false })!;
    this.root.append(Object.assign(document.createElement("p"), { textContent: matchMedia("(pointer: coarse)").matches ? "Tap to close" : "Click or press Escape to close" }));
    let armed = false;
    this.root.addEventListener("pointerdown", () => { armed = true; });
    this.root.addEventListener("click", () => { if (armed) this.close(); });
    this.root.addEventListener("keydown", event => {
      event.stopPropagation();
      if (event.key === "Escape") this.close();
    });
    this.root.addEventListener("fullscreenchange", () => { if (!document.fullscreenElement) this.close(); });
    this.before = document.activeElement;
    document.body.append(this.root);
    this.root.focus({ preventScroll: true });
    this.root.requestFullscreen?.({ navigationUI: "hide" }).catch(() => {});
    this.watch = new ResizeObserver(() => this.fitted());
    this.watch.observe(this.root);
  }

  fitted() {
    const { clientWidth, clientHeight } = this.root, grown = Math.min(devicePixelRatio, MOST / Math.max(clientWidth, clientHeight));
    const [width, height] = [clientWidth, clientHeight].map(side => Math.max(1, Math.round(side * grown)));
    if (this.closed || this.width === width && this.height === height) return;
    Object.assign(this, { width, height });
    this.sized({ width, height });
  }

  show(picture?: Picture | null) {
    const { canvas, pen } = this;
    if (!picture) return pen.clearRect(0, 0, canvas.width, canvas.height);
    const { width, height, wide, bytes } = picture;
    if (canvas.width !== width || canvas.height !== height) Object.assign(canvas, { width, height });
    pen.putImageData(new ImageData(new Uint8ClampedArray(bytes.buffer), wide, height), 0, 0);
  }

  close() {
    if (this.closed) return;
    this.closed = true;
    this.watch.disconnect();
    if (document.fullscreenElement === this.root) document.exitFullscreen().catch(() => {});
    this.root.remove();
    if (this.before instanceof HTMLElement || this.before instanceof SVGElement) this.before.focus({ preventScroll: true });
    this.over();
  }
}
