declare var pause: () => void;
const arrival = performance.getEntriesByType("navigation")[0];
if (!document.hidden && !location.hash && arrival && "type" in arrival && arrival.type === "navigate" && !performance.getEntriesByType("paint").length) {
  let left = 5;
  const again = () => pause();
  const url = URL.createObjectURL(new Blob(["(" + again.toString() + ")()"], { type: "text/javascript" }));
  requestAnimationFrame(() => { left = 0; });
  (globalThis.pause = () => {
    if (left-- > 0) document.write('<script src="' + url + '"></script>');
  })();
}
