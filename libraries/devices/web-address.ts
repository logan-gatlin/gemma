const veil = "•••", secrets = /(?<=^(?:[a-z]+:)?\/\/|^)[^/?#@]+(?=@)|(?<=[?&][^=&#]*=)[^&#]+|(?<=[?&])[^=&#]+(?=[&#]|$)|(?<=\/)[^/?#]{20,}/gi;

export const veiled = (address: string) => address.replace(secrets, veil);

export function unveiled(typed: string, before: string) {
  const kept = before.match(secrets) ?? [], count = typed.split(veil).length - 1;
  if (count && count !== kept.length) throw "Type the whole address again";
  let at = 0;
  return typed.replaceAll(veil, () => kept[at++]);
}

export function addressOf(text: string) {
  const typed = text.trim(), whole = /^[a-z]+:\/\//i.test(typed);
  if (!typed) return null;
  const url = URL.parse(whole ? typed.replace(/^http/i, "ws") : "ws://" + typed);
  if (!url || !/^wss?:$/.test(url.protocol)) throw "An address looks like wss://example.com/chat";
  if (!whole && !url.port && url.hostname.includes(".") && !/^[\d.]+$|\.local$/.test(url.hostname)) url.protocol = "wss:";
  url.hash = "";
  return url.href as `wss://${string}`;
}
