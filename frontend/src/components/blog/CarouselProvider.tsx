"use client";

import { useTranslations } from "next-intl";
import { useEffect } from "react";

const SELECTOR = ".post-carousel";

/** Current slide of a carousel track, from its scroll position. */
function currentIndex(track: HTMLElement): number {
  return track.clientWidth > 0 ? Math.round(track.scrollLeft / track.clientWidth) : 0;
}

/** Previous/next buttons and counter of the image carousels (```gallery carousel, lib/markdown.ts). Swipe, scroll
 * and arrow keys already work with CSS scroll-snap; this adds the buttons, keeps the counter in sync and gives the
 * controls their translated labels. Same global approach as CodeCopyProvider: the content comes from
 * `dangerouslySetInnerHTML`, so one provider at the root serves every carousel, also after client navigation. */
export function CarouselProvider() {
  const t = useTranslations("Gallery");

  useEffect(() => {
    const labels = { prev: t("carouselPrev"), next: t("carouselNext"), carousel: t("carousel") };

    function sync(carousel: HTMLElement) {
      const track = carousel.querySelector<HTMLElement>(".post-carousel__track");
      if (!track) return;
      const count = Number(carousel.getAttribute("data-count")) || track.children.length;
      const index = Math.min(currentIndex(track), count - 1);
      const counter = carousel.querySelector(".post-carousel__count");
      if (counter) counter.textContent = `${index + 1} / ${count}`;
      carousel.querySelectorAll<HTMLButtonElement>("[data-carousel-step]").forEach((button) => {
        const step = Number(button.getAttribute("data-carousel-step"));
        button.disabled = step < 0 ? index === 0 : index >= count - 1;
      });
    }

    function prepare(root: ParentNode) {
      root.querySelectorAll<HTMLElement>(`${SELECTOR}:not([data-ready])`).forEach((carousel) => {
        carousel.setAttribute("data-ready", "");
        carousel.setAttribute("aria-roledescription", labels.carousel);
        carousel.querySelectorAll<HTMLButtonElement>("[data-carousel-step]").forEach((button) => {
          button.setAttribute("aria-label", Number(button.getAttribute("data-carousel-step")) < 0 ? labels.prev : labels.next);
        });
        sync(carousel);
      });
    }

    function onClick(event: MouseEvent) {
      const button = (event.target as HTMLElement | null)?.closest<HTMLElement>("[data-carousel-step]");
      const carousel = button?.closest<HTMLElement>(SELECTOR);
      const track = carousel?.querySelector<HTMLElement>(".post-carousel__track");
      if (!button || !track) return;
      const step = Number(button.getAttribute("data-carousel-step"));
      track.scrollTo({ left: (currentIndex(track) + step) * track.clientWidth, behavior: "smooth" });
    }

    function onScroll(event: Event) {
      const track = event.target as HTMLElement | null;
      if (!(track instanceof HTMLElement) || !track.classList.contains("post-carousel__track")) return;
      const carousel = track.closest<HTMLElement>(SELECTOR);
      if (carousel) sync(carousel);
    }

    prepare(document);
    const observer = new MutationObserver(() => prepare(document));
    observer.observe(document.body, { childList: true, subtree: true });
    document.addEventListener("click", onClick);
    // scroll does not bubble: listen in the capture phase
    document.addEventListener("scroll", onScroll, true);
    return () => {
      observer.disconnect();
      document.removeEventListener("click", onClick);
      document.removeEventListener("scroll", onScroll, true);
    };
  }, [t]);

  return null;
}
