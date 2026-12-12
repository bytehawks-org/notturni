import { describe, expect, it } from "vitest";
import { responsiveImage } from "./responsive-image";

const ID = "4f0c2b1e-1111-4222-8333-944455556666";

describe("responsiveImage", () => {
  it("builds the srcset for public and private media", () => {
    const pub = `http://localhost:8000/storage/content/s/userdata/o/b/media/${ID}-1600x900.jpg`;
    const priv = `http://localhost:8000/api/v1/media/private/s/privdata/o/b/media/${ID}-1600x900.jpg`;
    for (const url of [pub, priv]) {
      const r = responsiveImage(url);
      expect(r?.width).toBe(1600);
      expect(r?.srcSet).toContain(`${url.replace(/\.jpg$/, "")}-1600.webp 1600w`);
    }
  });

  it("ignores names from other sites", () => {
    expect(responsiveImage(`https://example.com/img/${ID}-1600x900.jpg`)).toBeNull();
  });
});
