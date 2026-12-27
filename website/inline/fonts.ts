declare const fontList: [string, string, string][];
for (const [name, weight, body] of fontList)
  document.fonts.add(new FontFace(name, Uint8Array.from(atob(body), sign => sign.charCodeAt(0)), { weight }));
