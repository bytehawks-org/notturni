"use client";

import { useTranslations } from "next-intl";
import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState, type ReactNode } from "react";

import { CloseIcon } from "@/components/editor/icons";
import { responsiveImage } from "@/lib/responsive-image";
import type { ImageMetadata, ImageMetadataMap } from "@/lib/types";

interface LightboxItem {
  src: string;
  alt: string;
}

interface LightboxState {
  items: LightboxItem[];
  index: number;
  opener: HTMLElement | null;
}

const LightboxContext = createContext<((src: string, alt?: string) => void) | null>(null);

/** Adds the library metadata of one view; returns the function that removes it. */
const MetadataContext = createContext<((items: ImageMetadataMap) => () => void) | null>(null);

const SWIPE_THRESHOLD_PX = 50;

/** The keys are URLs as written in the content; the rendered `src` can be percent-encoded. */
function findMetadata(maps: ImageMetadataMap[], src: string): ImageMetadata | undefined {
  for (const map of maps) {
    if (Object.hasOwn(map, src)) return map[src];
    const key = Object.keys(map).find((k) => encodeURI(k) === src);
    if (key !== undefined) return map[key];
  }
  return undefined;
}

/** Raccoglie le immagini del gruppo gallery di `el` (immagine o pulsante di
 * ingrandimento). Gli id di gruppo sono contatori per-render (g1, g2...) e
 * possono collidere tra post nello stesso documento: si limita la ricerca al
 * `.post-gallery` più vicino. Policy per le tile sensibili: restano nella
 * navigazione solo se già rivelate (checkbox spuntato); quelle nascoste
 * vengono saltate, così la lightbox non mostra mai un contenuto non
 * richiesto. Ritorna null se `el` non è in una gallery. */
function collectGroup(el: HTMLElement, src: string): { items: LightboxItem[]; index: number } | null {
  const container = el.closest<HTMLElement>(".post-gallery");
  const gid = el.getAttribute("data-gallery");
  if (!container || !gid) return null;
  const own = Number(el.getAttribute("data-gallery-index"));
  const imgs = Array.from(container.querySelectorAll<HTMLImageElement>("img[data-gallery]"))
    .filter((i) => i.getAttribute("data-gallery") === gid)
    .filter((i) => {
      if (Number(i.getAttribute("data-gallery-index")) === own) return true;
      const wrapper = i.closest(".sensitive-image-wrapper");
      if (!wrapper) return true;
      return !!wrapper.querySelector<HTMLInputElement>(".sensitive-image-toggle")?.checked;
    })
    .sort((x, y) => Number(x.getAttribute("data-gallery-index")) - Number(y.getAttribute("data-gallery-index")));
  const index = imgs.findIndex((i) => Number(i.getAttribute("data-gallery-index")) === own);
  if (index < 0) return null;
  const items = imgs.map((i) => ({ src: i.getAttribute("src") ?? "", alt: i.getAttribute("alt") ?? "" }));
  items[index] = { src: src || items[index].src, alt: items[index].alt };
  return { items, index };
}

/**
 * Rifinitura #1: lightbox per le immagini pubblicate. Montato una sola volta
 * alla radice (app/layout.tsx) così un solo overlay serve tutte le pagine
 * pubbliche (blog, post, media) senza duplicare stato.
 *
 * Le immagini non segnalate sono cliccabili direttamente (attributo
 * `data-lightbox` sull'`<img>`, vedi lib/markdown.ts e CoverImage.tsx). Le
 * immagini segnalate come sensibili restano un problema a parte: il primo
 * click/tap le rivela (trucco CSS label→checkbox esistente, vedi
 * `.sensitive-image-wrapper` in globals.css) e solo dopo compare, in alto a
 * destra, il pulsante `.lightbox-expand-btn` per ingrandirle — mai le due
 * cose insieme sullo stesso click, altrimenti chi non vuole vedere
 * l'immagine se la troverebbe comunque ingrandita in faccia.
 */
export function LightboxProvider({ children }: { children: ReactNode }) {
  const tl = useTranslations("Lightbox");
  const tg = useTranslations("Gallery");
  const [state, setState] = useState<LightboxState | null>(null);
  const [metadata, setMetadata] = useState<ImageMetadataMap[]>([]);
  const register = useCallback((items: ImageMetadataMap) => {
    setMetadata((all) => [...all, items]);
    return () => setMetadata((all) => all.filter((m) => m !== items));
  }, []);
  const dialogRef = useRef<HTMLDivElement>(null);
  const closeRef = useRef<HTMLButtonElement>(null);
  const stripRef = useRef<HTMLDivElement>(null);
  const touchX = useRef<number | null>(null);

  const openFrom = useCallback((src: string, alt: string, opener: HTMLElement | null, group?: HTMLElement) => {
    const g = group ? collectGroup(group, src) : null;
    setState({ items: g?.items ?? [{ src, alt }], index: g?.index ?? 0, opener });
  }, []);
  const open = useCallback(
    (src: string, alt: string = "") => openFrom(src, alt, document.activeElement as HTMLElement | null),
    [openFrom],
  );
  const stateRef = useRef<LightboxState | null>(null);
  useEffect(() => {
    stateRef.current = state;
  }, [state]);
  const close = useCallback(() => {
    stateRef.current?.opener?.focus?.();
    setState(null);
  }, []);
  const go = useCallback((to: number | "first" | "last" | "prev" | "next") => {
    setState((s) => {
      if (!s) return s;
      const last = s.items.length - 1;
      const raw = to === "first" ? 0 : to === "last" ? last : to === "prev" ? s.index - 1 : to === "next" ? s.index + 1 : to;
      const index = Math.min(last, Math.max(0, raw));
      return index === s.index ? s : { ...s, index };
    });
  }, []);

  // Delega globale invece di un listener per immagine: sia il contenuto dei
  // post (HTML iniettato via dangerouslySetInnerHTML in FragmentReader) sia
  // le cover renderizzate da Server Component passano dagli stessi due
  // marcatori (`[data-lightbox]` sull'immagine, `.lightbox-expand-btn` sul
  // pulsante) senza bisogno di un handler React per ciascuna.
  useEffect(() => {
    function onClick(event: MouseEvent) {
      const target = event.target as HTMLElement | null;
      if (!target) return;

      const expandBtn = target.closest<HTMLElement>(".lightbox-expand-btn");
      if (expandBtn) {
        // dentro un <label> (trucco sensitive-image-wrapper): senza questo,
        // il click continuerebbe a "bollare" anche il toggle del checkbox.
        event.preventDefault();
        event.stopPropagation();
        const src = expandBtn.getAttribute("data-lightbox-src");
        if (src) openFrom(src, expandBtn.getAttribute("data-lightbox-alt") ?? "", expandBtn, expandBtn);
        return;
      }

      const img = target.closest<HTMLElement>("img[data-lightbox]");
      if (img) {
        // Un'immagine di contenuto può trovarsi dentro un link Markdown
        // (`[![alt](src)](href)`): senza questo lo stesso click apre la
        // lightbox *e* segue il link, portando via dal post.
        event.preventDefault();
        openFrom(img.getAttribute("src") ?? "", img.getAttribute("alt") ?? "", img, img);
      }
    }
    document.addEventListener("click", onClick);
    return () => document.removeEventListener("click", onClick);
  }, [openFrom]);

  // Le stesse immagini sono raggiungibili da tastiera (tabIndex sull'img,
  // impostato in lib/markdown.ts/CoverImage) — qui basta intercettare
  // Invio/Spazio con la stessa delega globale del click, senza un handler
  // per immagine.
  useEffect(() => {
    function onKeyDown(event: KeyboardEvent) {
      if (event.key !== "Enter" && event.key !== " ") return;
      const target = event.target as HTMLElement | null;
      const img = target?.closest<HTMLElement>("img[data-lightbox]");
      if (img) {
        event.preventDefault();
        openFrom(img.getAttribute("src") ?? "", img.getAttribute("alt") ?? "", img, img);
      }
    }
    document.addEventListener("keydown", onKeyDown);
    return () => document.removeEventListener("keydown", onKeyDown);
  }, [openFrom]);

  const isOpen = state !== null;
  useEffect(() => {
    if (!isOpen) return;
    closeRef.current?.focus();
    function onKeyDown(event: KeyboardEvent) {
      if (event.key === "Escape") {
        close();
      } else if (event.key === "ArrowLeft") {
        go("prev");
      } else if (event.key === "ArrowRight") {
        go("next");
      } else if (event.key === "Home") {
        event.preventDefault();
        go("first");
      } else if (event.key === "End") {
        event.preventDefault();
        go("last");
      } else if (event.key === "Tab") {
        const focusable = Array.from(
          dialogRef.current?.querySelectorAll<HTMLElement>("button:not([disabled])") ?? [],
        );
        if (focusable.length === 0) return;
        const first = focusable[0];
        const last = focusable[focusable.length - 1];
        const active = document.activeElement;
        if (!dialogRef.current?.contains(active)) {
          event.preventDefault();
          first.focus();
        } else if (event.shiftKey && active === first) {
          event.preventDefault();
          last.focus();
        } else if (!event.shiftKey && active === last) {
          event.preventDefault();
          first.focus();
        }
      }
    }
    document.addEventListener("keydown", onKeyDown);
    const previousOverflow = document.body.style.overflow;
    document.body.style.overflow = "hidden";
    return () => {
      document.removeEventListener("keydown", onKeyDown);
      document.body.style.overflow = previousOverflow;
    };
  }, [isOpen, close, go]);

  const value = useMemo(() => open, [open]);

  const current = state?.items[state.index];
  const meta = current ? findMetadata(metadata, current.src) : undefined;
  // the alt written in the content wins; the library value is only a fallback
  const alt = current ? current.alt || meta?.alt_text || "" : "";
  const title = meta?.title ?? "";
  const caption = meta?.caption ?? "";
  const hasText = !!(title || caption);
  const hasStrip = state !== null && state.items.length > 1;

  // Keeps the active thumbnail visible in the horizontal strip. jsdom has no scrollIntoView.
  const activeIndex = state?.index;
  useEffect(() => {
    if (activeIndex === undefined) return;
    const active = stripRef.current?.querySelector<HTMLElement>('[aria-current="true"]');
    active?.scrollIntoView?.({ block: "nearest", inline: "center" });
  }, [activeIndex]);

  return (
    <LightboxContext.Provider value={value}>
      <MetadataContext.Provider value={register}>{children}</MetadataContext.Provider>
      {state && (
        <div
          ref={dialogRef}
          role="dialog"
          aria-modal="true"
          aria-label={alt || title || tg("label")}
          onClick={close}
          onTouchStart={(e) => {
            touchX.current = e.touches[0]?.clientX ?? null;
          }}
          onTouchEnd={(e) => {
            const start = touchX.current;
            touchX.current = null;
            const end = e.changedTouches[0]?.clientX;
            if (start === null || end === undefined) return;
            const dx = end - start;
            if (Math.abs(dx) >= SWIPE_THRESHOLD_PX) go(dx < 0 ? "next" : "prev");
          }}
          className="fixed inset-0 z-[100] flex flex-col items-center justify-center gap-3 bg-black/90 p-6"
        >
          <button
            ref={closeRef}
            type="button"
            onClick={close}
            aria-label={tl("close")}
            className="absolute right-4 top-4 flex h-10 w-10 items-center justify-center rounded-full text-white/80 hover:bg-white/10 hover:text-white [&>svg]:h-5 [&>svg]:w-5"
          >
            <CloseIcon />
          </button>
          {state.items.length > 1 && (
            <>
              <button
                type="button"
                onClick={(e) => {
                  e.stopPropagation();
                  go("prev");
                }}
                disabled={state.index === 0}
                aria-label={tl("prev")}
                className="absolute left-4 top-1/2 flex h-10 w-10 -translate-y-1/2 items-center justify-center rounded-full text-xl text-white/80 hover:bg-white/10 hover:text-white disabled:opacity-30"
              >
                <span aria-hidden="true">&#8249;</span>
              </button>
              <button
                type="button"
                onClick={(e) => {
                  e.stopPropagation();
                  go("next");
                }}
                disabled={state.index === state.items.length - 1}
                aria-label={tl("next")}
                className="absolute right-4 top-1/2 flex h-10 w-10 -translate-y-1/2 items-center justify-center rounded-full text-xl text-white/80 hover:bg-white/10 hover:text-white disabled:opacity-30"
              >
                <span aria-hidden="true">&#8250;</span>
              </button>
              <p
                aria-live="polite"
                className="absolute left-1/2 top-4 -translate-x-1/2 text-sm text-white/80"
              >
                {tl("counter", { current: state.index + 1, total: state.items.length })}
              </p>
            </>
          )}
          {/* eslint-disable-next-line @next/next/no-img-element -- URL storage esterno arbitrario */}
          <img
            src={state.items[state.index].src}
            alt={alt}
            onClick={(e) => e.stopPropagation()}
            className={`${hasText || hasStrip ? "max-h-[55vh]" : "max-h-[90vh]"} min-h-0 max-w-full rounded-md object-contain shadow-2xl`}
          />
          {hasText && (
            <div
              onClick={(e) => e.stopPropagation()}
              className="max-h-[18vh] max-w-2xl shrink-0 overflow-y-auto text-center text-sm text-white/80"
            >
              {title && <p className="font-medium text-white">{title}</p>}
              {caption && <p className="whitespace-pre-line">{caption}</p>}
            </div>
          )}
          {hasStrip && (
            // Clicks and touches on the strip stay inside it: they must not close the dialog
            // or start a swipe that changes the image.
            <div
              ref={stripRef}
              role="group"
              aria-label={tl("thumbnails")}
              onClick={(e) => e.stopPropagation()}
              onTouchStart={(e) => e.stopPropagation()}
              onTouchEnd={(e) => e.stopPropagation()}
              className="flex w-full max-w-2xl shrink-0 gap-2 overflow-x-auto p-1"
            >
              {state.items.map((item, i) => {
                const variant = responsiveImage(item.src);
                const current = i === state.index;
                return (
                  <button
                    key={`${i}-${item.src}`}
                    type="button"
                    onClick={() => go(i)}
                    aria-label={tl("thumbnail", { current: i + 1, total: state.items.length })}
                    aria-current={current ? "true" : undefined}
                    className={`h-14 w-14 shrink-0 overflow-hidden rounded-md border-2 ${
                      current ? "border-white" : "border-transparent opacity-60 hover:opacity-100"
                    }`}
                  >
                    {/* eslint-disable-next-line @next/next/no-img-element -- URL storage esterno arbitrario */}
                    <img
                      src={item.src}
                      srcSet={variant?.srcSet}
                      sizes={variant ? "56px" : undefined}
                      alt=""
                      loading="lazy"
                      className="h-full w-full object-cover"
                    />
                  </button>
                );
              })}
            </div>
          )}
        </div>
      )}
    </LightboxContext.Provider>
  );
}

/** Gives the lightbox the library title, caption and alt of the images of a view. Renders
 * nothing; usable from a Server Component. */
export function LightboxMetadata({ items }: { items?: ImageMetadataMap }) {
  const register = useContext(MetadataContext);
  useEffect(() => {
    if (items && register) return register(items);
  }, [items, register]);
  return null;
}

/** `open(src, alt?)`: apre la lightbox su un'immagine. Usato solo da
 * CoverImage — il resto (immagini di contenuto) passa dalla delega globale
 * sopra, senza dover risalire al context da un Server Component. */
export function useLightbox(): (src: string, alt?: string) => void {
  const ctx = useContext(LightboxContext);
  if (!ctx) throw new Error("useLightbox deve essere usato dentro LightboxProvider");
  return ctx;
}
