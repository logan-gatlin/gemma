const $ = (at: string, from: Element) => from.querySelector<HTMLElement>(at)!, phone = document.documentElement.dataset.device === "phone";
const select = (at: Node) => { const range = document.createRange(), chosen = getSelection()!; range.selectNodeContents(at); chosen.removeAllRanges(); chosen.addRange(range); };
const copy = async (words: string) => { try { await navigator.clipboard.writeText(words); return true; } catch { return false; } };

for (const box of document.querySelectorAll("[data-install]")) {
  const button = $("button", box), line = $("code", box), said = $("[data-said]", box);
  if (!phone) {
    button.addEventListener("click", async () => {
      if (await copy(line.textContent)) said.textContent = "Copied. Paste it in a terminal and press Enter.";
      else { select(line); said.textContent = "The line is selected. Copy it, and paste it in a terminal."; }
    });
    continue;
  }
  const url = new URL(".", location.href).href;
  button.textContent = "Send it to your computer";
  line.textContent = url.replace(/^https?:\/\/|\/$/g, ""); line.hidden = true;
  button.addEventListener("click", async () => {
    try { return await navigator.share({ title: "Gemma", url }); } catch (error) { if (error instanceof Error && error.name === "AbortError") return; }
    line.hidden = false;
    if (await copy(url)) said.textContent = "The address is copied. Send it to yourself, and open it on your computer.";
    else { select(line); said.textContent = "Open this address on your computer."; }
  });
}

export async function news() {
  const latest: { version: string; name: string } | null = await fetch("latest.json").then(answer => answer.ok ? answer.json() : null).catch(() => null);
  if (latest?.version && latest.name) for (const at of document.querySelectorAll('[data-fill="latest"]')) at.textContent = `${latest.version}, ${latest.name}`;
}
