(async () => {
  const canvas = document.querySelector("canvas");
  const samples = [], edits = [];
  const now = () => performance.timeOrigin + performance.now();
  let start, end, graphics;
  function drawn({ detail }) {
    graphics = detail.graphics;
    if (detail.pointer >= start && detail.pointer < end) samples.push(detail.end - detail.pointer);
    if (detail.edit >= start) edits.push(detail.end - detail.edit);
  }
  const point = (type, t) => canvas.dispatchEvent(new PointerEvent(type, {
    pointerType: "mouse", isPrimary: true, bubbles: true, buttons: type === "pointerup" ? 0 : 1,
    clientX: innerWidth * (.5 + .08 * Math.cos(t / 540)),
    clientY: innerHeight * (.5 + .08 * Math.sin(t / 540)),
  }));
  const quantile = (times, q) => {
    times.sort((a, b) => a - b);
    return times.length ? +times[Math.ceil(times.length * q) - 1].toFixed(1) : null;
  };
  dispatchEvent(new Event("gemma-feel"));
  addEventListener("gemma-drawn", drawn);
  try {
    start = now();
    end = start + 6000;
    point("pointerdown", 0);
    while (now() < end) {
      await new Promise(requestAnimationFrame);
      point("pointermove", now() - start);
    }
    point("pointerup", 6000);
    if (!edits.length) console.log("Change a value in Gemma within 15 seconds.");
    for (let i = 0; i < 150 && (i < 5 || !edits.length); i++) await new Promise(done => setTimeout(done, 100));
    return {
      graphics, picturesPerSecond: +(samples.length / 6).toFixed(1),
      medianMs: quantile(samples, .5), p95Ms: quantile(samples, .95),
      worstMs: quantile(samples, 1), gemmaEditMs: quantile(edits, .5),
    };
  } finally {
    removeEventListener("gemma-drawn", drawn);
  }
})()
