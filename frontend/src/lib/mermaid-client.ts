/** Client-side rendering of Mermaid diagrams (```mermaid fences, see lib/markdown.ts).
 * The library is loaded on demand, only on pages that contain a diagram, and runs with
 * `securityLevel: "strict"`: no HTML labels, no click handlers, output sanitized by Mermaid. */

type MermaidApi = typeof import("mermaid").default;

let loader: Promise<MermaidApi> | null = null;
let initializedTheme: string | null = null;
let counter = 0;

/** "dark" or "default", from the theme of the platform (`data-theme` on <html>, else the system). */
export function mermaidTheme(): "dark" | "default" {
  if (typeof document === "undefined") return "default";
  const attr = document.documentElement.getAttribute("data-theme");
  if (attr === "dark") return "dark";
  if (attr === "light") return "default";
  return window.matchMedia?.("(prefers-color-scheme: dark)").matches ? "dark" : "default";
}

async function mermaid(): Promise<MermaidApi> {
  loader ??= import("mermaid").then((m) => m.default);
  const api = await loader;
  const theme = mermaidTheme();
  if (initializedTheme !== theme) {
    api.initialize({ startOnLoad: false, securityLevel: "strict", theme, fontFamily: "inherit" });
    initializedTheme = theme;
  }
  return api;
}

/** SVG markup of a diagram; throws with the Mermaid message when the source is not valid. */
export async function renderMermaidSvg(source: string): Promise<string> {
  const api = await mermaid();
  counter += 1;
  const { svg } = await api.render(`noct-mermaid-${counter}`, source);
  return svg;
}
