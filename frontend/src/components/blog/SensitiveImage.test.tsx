import { render } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { SensitiveImage } from "@/components/blog/SensitiveImage";

const base = {
  src: "https://example.com/cover.jpg",
  className: "h-40",
  revealLabel: "Mostra",
  sensitiveLabel: "Contenuto sensibile",
};

describe("SensitiveImage (non-sensitive cover)", () => {
  it("uses the expand label as alt when alt is empty, and drops aria-label", () => {
    const { container } = render(<SensitiveImage {...base} sensitive={false} alt="" expandLabel="Ingrandisci" />);
    const img = container.querySelector("img");
    expect(img).not.toBeNull();
    expect(img?.getAttribute("alt")).toBe("Ingrandisci");
    expect(img?.getAttribute("role")).toBe("button");
    expect(img?.getAttribute("tabindex")).toBe("0");
    expect(img?.hasAttribute("aria-label")).toBe(false);
    expect(img?.hasAttribute("data-lightbox")).toBe(true);
  });

  it("keeps a real alt text", () => {
    const { container } = render(
      <SensitiveImage {...base} sensitive={false} alt="Synthetic caption" expandLabel="Ingrandisci" />,
    );
    expect(container.querySelector("img")?.getAttribute("alt")).toBe("Synthetic caption");
  });
});
