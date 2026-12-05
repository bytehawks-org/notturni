import "server-only";

import { createHighlighter, type Highlighter } from "shiki";

/** Light/dark themes of the code blocks: dual Shiki theme with CSS variables
 * (`--shiki-light`/`--shiki-dark`), read by globals.css based on the
 * `data-theme` attribute on the root (same mechanism as the rest of the
 * platform light/dark theme). */
export const SHIKI_THEME_LIGHT = "github-light";
export const SHIKI_THEME_DARK = "github-dark";

// One shared highlighter for the Next.js server process. It is created
// without languages. Languages are loaded on demand by ensureLanguagesLoaded. This avoids
// paying the cost of ~200 bundled Shiki grammars when an installation never
// uses them all.
let highlighterPromise: Promise<Highlighter> | null = null;

function getHighlighter(): Promise<Highlighter> {
  if (!highlighterPromise) {
    highlighterPromise = createHighlighter({ themes: [SHIKI_THEME_LIGHT, SHIKI_THEME_DARK], langs: [] });
  }
  return highlighterPromise;
}

const FENCE_LANG_RE = /^`{3,}[ \t]*([a-zA-Z0-9_+#.-]+)/gm;
const NO_HIGHLIGHT_LANGS = new Set(["text", "plaintext", "plain", "txt", "gallery", ""]);

/** Loads the languages cited in the ```` ```lang ```` fences of a document (if not already
 * loaded on the shared highlighter), **before** a synchronous render of markdown-it. Loading the Shiki grammars is
 * asynchronous, which is incompatible with the synchronous `highlight` hook of markdown-it.
 * Always await this function before `renderer.render()`. An unknown
 * language to Shiki does not block the rendering of the post. The fence
 * stays plain text without highlighting. The failure is silent here and is also
 * handled in the `highlight` callback. */
export async function ensureLanguagesLoaded(markdown: string): Promise<Highlighter> {
  const highlighter = await getHighlighter();
  const wanted = new Set<string>();
  let match: RegExpExecArray | null;
  FENCE_LANG_RE.lastIndex = 0;
  while ((match = FENCE_LANG_RE.exec(markdown))) {
    const lang = match[1].toLowerCase();
    if (!NO_HIGHLIGHT_LANGS.has(lang)) wanted.add(lang);
  }
  const loaded = new Set(highlighter.getLoadedLanguages());
  const toLoad = [...wanted].filter((lang) => !loaded.has(lang));
  // loadLanguage can throw synchronously for an unknown language: wrap it in
  // an async function so that every failure is swallowed.
  await Promise.all(
    toLoad.map(async (lang) => {
      try {
        await highlighter.loadLanguage(lang as never);
      } catch {
        // Unknown language: the fence stays plain text.
      }
    }),
  );
  return highlighter;
}

/** `highlight` callback of markdown-it (synchronous). The passed highlighter has
 * already been prepared by `ensureLanguagesLoaded` for the current document.
 * It returns `""` (no highlighting, markdown-it falls back to plain escaping)
 * if the language is not recognized or was not loaded. */
export function highlightCode(highlighter: Highlighter, code: string, lang: string): string {
  const language = lang.toLowerCase();
  if (NO_HIGHLIGHT_LANGS.has(language) || !highlighter.getLoadedLanguages().includes(language)) return "";
  try {
    return highlighter.codeToHtml(code, {
      lang: language,
      themes: { light: SHIKI_THEME_LIGHT, dark: SHIKI_THEME_DARK },
      defaultColor: false,
    });
  } catch {
    return "";
  }
}
