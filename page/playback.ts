import { standard } from "../libraries/core/blocks.ts";

export interface Playback { readonly player: string; readonly worklet: string; readonly deferred: boolean }

let context: AudioContext | undefined, loaded: Promise<void> | undefined, users = 0;
export function playback(scene: HTMLElement, url: string, hz: number, connect: (port: MessagePort | null) => void) {
  let node: AudioWorkletNode | undefined, seen = false, hidden = false, live = false, closed = false;
  const available = () => live && seen && !hidden && !document.hidden && !closed;
  function stop() {
    if (!node) return;
    connect(null);
    node.disconnect();
    node.port.postMessage(null);
    node = undefined;
  }
  function update() {
    if (!available() || context?.state !== "running") stop();
    if (available() && (context || navigator.userActivation?.hasBeenActive)) void start();
  }
  async function start(event?: Event) {
    if (closed || node || event && !event.isTrusted) return;
    try {
      if (!context) {
        context = new AudioContext({ sampleRate: standard, latencyHint: "interactive" });
        if (!context.audioWorklet) throw new Error("AudioWorklet needs a secure page");
      }
      const audio = context;
      audio.addEventListener("statechange", update);
      if (audio.state !== "running") {
        if (!event && audio.state === "closed") return;
        await audio.resume();
      }
      if (!available() || node) return;
      await (loaded ??= audio.audioWorklet.addModule(url));
      if (!available() || node || audio.state !== "running") return;
      node = new AudioWorkletNode(audio, "gemma", { numberOfInputs: 0, outputChannelCount: [2], processorOptions: { hz } });
      const { port1, port2 } = new MessageChannel();
      node.port.postMessage(port1, [port1]);
      node.connect(audio.destination);
      connect(port2);
    } catch (error) {
      loaded = undefined;
      stop();
      console.error("The page could not play sound.", error);
    }
  }
  const change = (event: Event) => { hidden = event.type === "pagehide"; update(); };
  const view = new IntersectionObserver(entries => {
    const { isIntersecting, intersectionRatio } = entries[entries.length - 1];
    seen = isIntersecting && intersectionRatio > 0;
    update();
  }, { threshold: [0, Number.EPSILON] });
  users++;
  view.observe(scene);
  document.addEventListener("visibilitychange", update);
  for (const name of ["pagehide", "pageshow"]) window.addEventListener(name, change);
  for (const name of ["click", "keydown"]) window.addEventListener(name, start, true);
  return {
    show(value: boolean) { live = value; update(); },
    restart() { stop(); update(); },
    close() {
      closed = true;
      stop();
      view.disconnect();
      document.removeEventListener("visibilitychange", update);
      for (const name of ["pagehide", "pageshow"]) window.removeEventListener(name, change);
      for (const name of ["click", "keydown"]) window.removeEventListener(name, start, true);
      context?.removeEventListener("statechange", update);
      if (!--users) {
        void context?.close();
        context = loaded = undefined;
      }
    },
  };
}
