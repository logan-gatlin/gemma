import type { Gesture, Watch } from "./remote.ts";
import { follow } from "./facts.ts";
import type { News, Order, Plan, Said } from "./worker.ts";

let measuring = new URL(location.href).searchParams.has("feel");
const note = document.querySelector("output")!;
let leading = false;
let canvas = document.querySelector("canvas")!, worker: Worker | undefined, watches: readonly string[] = [], told: Record<string, readonly unknown[]> = {};
let cable: WebSocket, plan: Plan | undefined, audio: ReturnType<typeof import("./playback.ts").playback> | undefined;

async function listenTo(next: Plan) {
  const play = next.audio;
  if (!play || audio) return;
  const { playback } = await import(new URL(play.player, location.href).href) as typeof import("./playback.ts");
  if (plan !== next || audio) return;
  audio = playback(canvas, new URL(play.worklet, location.href).href, next.live[2], port => send(["listen", 1, port], port ? [port] : []));
  audio.show(true);
}
const scene = { tell(wheel = 0) {
  if (!plan) return;
  const changes = news(canvas, [canvas.clientWidth * devicePixelRatio, canvas.clientHeight * devicePixelRatio], watches, told, wheel);
  if (measuring && changes["mouse:"]) send(["feel", 1, performance.timeOrigin + performance.now(), 0]);
  if (Object.keys(changes).length) send(["touch", 1, changes]);
} };
const { facts, listen, news } = follow(new Set([scene]), () => canvas);

function send(order: Order, transfer: Transferable[] = []) {
  worker?.postMessage(order, transfer);
}

function open(next: Plan) {
  if (worker && plan?.engine === next.engine && plan.live[2] === next.live[2]) {
    plan = next;
    send(["update", 1, location.href, plan]);
    return;
  }
  if (worker) {
    audio?.close();
    audio = undefined;
    worker.terminate();
    const element = document.createElement("canvas");
    canvas.replaceWith(element);
    canvas = element;
  }
  plan = next;
  note.textContent = "Preparing the picture…";
  const engine = worker = new Worker(next.engine, { type: "module" });
  engine.onmessage = ({ data: [id, name, given] }: MessageEvent<Said>) => {
    if (!id || worker !== engine) return;
    if (name === "dark" || name === "live") {
      canvas.style.visibility = name === "dark" ? "hidden" : "";
      note.textContent = name === "dark" ? "Waiting for a picture…" : "";
    }
    if (name === "ready" && !plan?.shown[0]) note.textContent = "Waiting for a picture…";
    if (name === "drawn") dispatchEvent(new CustomEvent("gemma-drawn", { detail: given }));
    if (name === "watches") {
      listen(watches = given);
      scene.tell();
    }
    if (cable.readyState !== WebSocket.OPEN) return;
    if ((name === "audible" || name === "ready" && !plan?.audio?.deferred) && plan) void listenTo(plan);
    if (name === "clear") note.textContent = canvas.style.visibility ? "Waiting for a picture…" : "";
    if (name === "ready" || name === "received" || name === "clear") cable.send(name);
    if (name === "gifts" || name === "cards" || name === "answer") cable.send(given);
    if (name === "fault" || name === "trouble") {
      const message = given.split("\n")[0].replace(/https?:\/\/[^\s)]+/g, "a page file");
      console.error(message);
      note.textContent = message;
      cable.send(JSON.stringify({ [name]: message }));
      if (name === "fault") plan = undefined;
    }
  };
  const surface = canvas.transferControlToOffscreen();
  watches = Object.keys(facts);
  told = {};
  const given: News = news(canvas, [canvas.clientWidth * devicePixelRatio, canvas.clientHeight * devicePixelRatio], watches, told);
  send(["open", 1, location.href, plan, surface, given], [surface]);
  if (measuring) send(["feel", 1, 0, 0]);
  send(["look", 1, 2]);
}

function connect() {
  const url = new URL("cable", location.href);
  url.protocol = "ws:";
  if (measuring) url.search = "feel";
  cable = new WebSocket(url);
  cable.binaryType = "arraybuffer";
  cable.onmessage = ({ data }: MessageEvent<string | ArrayBuffer>) => {
    if (data === "lead" || data === "watch") {
      leading = data === "lead";
      send(["lead", 1, leading]);
    }
    else if (data === "received") send(["received", 1]);
    else if (data === "seen") send(["seen", 1]);
    else if (typeof data === "string" && data.startsWith("edit ")) send(["feel", 1, 0, Number(data.slice(5))]);
    else if (typeof data === "string") {
      const message = JSON.parse(data) as Plan | Watch | Gesture | [...Plan["live"]];
      if (Array.isArray(message)) {
        if (plan) {
          const live = message as Plan["live"];
          plan = { ...plan, live };
          send(["settings", 1, live]);
        }
      }
      else if ("live" in message) open(message);
      else send(["cards", 1, message]);
    }
    else send(["arrive", 1, data], [data]);
  };
  cable.onclose = () => {
    audio?.close();
    audio = undefined;
    leading = false;
    plan = undefined;
    if (worker) {
      worker.onmessage = null;
      send(["lead", 1, false]);
      send(["listen", 1, null]);
      send(["look", 1, 1]);
    }
    note.textContent = "Waiting for Gemma…";
    setTimeout(connect, 750);
  };
}
for (const event of ["pointerdown", "keydown", "wheel", "focus"] as const) {
  addEventListener(event, () => { if (cable.readyState === WebSocket.OPEN) cable.send("use"); });
}
addEventListener("pointermove", () => {
  if (!leading && cable.readyState === WebSocket.OPEN) cable.send("use");
  scene.tell();
});
addEventListener("resize", () => scene.tell());
addEventListener("gemma-feel", () => {
  measuring = true;
  send(["feel", 1, 0, 0]);
  if (cable.readyState === WebSocket.OPEN) cable.send("feel");
});
connect();
