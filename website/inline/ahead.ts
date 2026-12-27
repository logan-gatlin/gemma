declare const destination: string;
addEventListener("load", () => setTimeout(() => fetch(destination, { priority: "low" })
  .then(answer => answer.blob()).catch(() => {}).then(() => {
    if (HTMLScriptElement.supports?.("speculationrules")) document.head.append(document.querySelector<HTMLTemplateElement>("#next")!.content);
  }), 300));
