import { fireEvent, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { LightboxMetadata, LightboxProvider } from "@/components/Lightbox";
import type { ImageMetadataMap } from "@/lib/types";
import { renderWithIntl } from "@/test/render";

const items: ImageMetadataMap = {
  "https://example.com/a.jpg": { title: "Titolo A", caption: "Didascalia A", alt_text: "Alt libreria A" },
  "https://example.com/città.jpg": { title: "Città", caption: null, alt_text: "" },
};

function setup(html: string, map: ImageMetadataMap | undefined = items) {
  renderWithIntl(
    <LightboxProvider>
      <LightboxMetadata items={map} />
      <div dangerouslySetInnerHTML={{ __html: html }} />
    </LightboxProvider>,
  );
  fireEvent.click(document.querySelector("img")!);
  return screen.getByRole("dialog");
}

const img = (src: string, alt: string) => `<img src="${src}" alt="${alt}" data-lightbox="1">`;

describe("Lightbox library metadata", () => {
  it("shows title and caption, and keeps the alt written in the content", () => {
    const dialog = setup(img("https://example.com/a.jpg", "Alt contenuto"));
    expect(screen.getByText("Titolo A")).toBeTruthy();
    expect(screen.getByText("Didascalia A")).toBeTruthy();
    expect(dialog.querySelector("img")!.getAttribute("alt")).toBe("Alt contenuto");
  });

  it("falls back to the library alt", () => {
    const dialog = setup(img("https://example.com/a.jpg", ""));
    expect(dialog.querySelector("img")!.getAttribute("alt")).toBe("Alt libreria A");
    expect(dialog.getAttribute("aria-label")).toBe("Alt libreria A");
  });

  it("matches a percent-encoded src", () => {
    setup(img("https://example.com/citt%C3%A0.jpg", "x"));
    expect(screen.getByText("Città")).toBeTruthy();
  });

  it("shows no text for an image without metadata", () => {
    const dialog = setup(img("https://example.com/other.jpg", ""));
    expect(dialog.querySelector("p")).toBeNull();
    expect(dialog.querySelector("img")!.getAttribute("alt")).toBe("");
  });

  it("keeps the dialog open on a click on the caption", () => {
    setup(img("https://example.com/a.jpg", "x"));
    fireEvent.click(screen.getByText("Didascalia A"));
    expect(screen.queryByRole("dialog")).toBeTruthy();
  });
});
