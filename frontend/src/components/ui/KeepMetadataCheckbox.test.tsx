// @vitest-environment jsdom
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

vi.mock("next-intl", () => ({ useTranslations: () => (key: string) => key }));

import { FaviconUpload } from "@/components/dashboard/blog/FaviconUpload";
import { api } from "@/lib/api";

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

const file = new File(["x"], "icon.png", { type: "image/png" });

describe("keep metadata option", () => {
  it("is off by default and follows the checkbox on upload", async () => {
    const onUpload = vi.fn(async () => null);
    const { container } = render(<FaviconUpload value={null} onUpload={onUpload} onRemove={async () => {}} />);
    const input = container.querySelector('input[type="file"]') as HTMLInputElement;
    const box = screen.getByRole("checkbox") as HTMLInputElement;
    expect(box.checked).toBe(false);

    fireEvent.change(input, { target: { files: [file] } });
    await waitFor(() => expect(onUpload).toHaveBeenLastCalledWith(file, false));
    await waitFor(() => expect(box.disabled).toBe(false));

    fireEvent.click(box);
    fireEvent.change(input, { target: { files: [file] } });
    await waitFor(() => expect(onUpload).toHaveBeenLastCalledWith(file, true));
  });

  it("sends keep_metadata only when requested", async () => {
    const fetchMock = vi.fn<typeof fetch>(async () => new Response("{}", { status: 200, headers: { "content-type": "application/json" } }));
    vi.stubGlobal("fetch", fetchMock);
    const calls = [
      (keep?: boolean) => api.users.uploadAvatar("t", file, keep),
      (keep?: boolean) => api.blogs.uploadFavicon("t", "diario", file, keep),
      (keep?: boolean) => api.seo.uploadSocial("t", file, keep),
    ];
    for (const call of calls) {
      await call();
      expect((fetchMock.mock.lastCall?.[1]?.body as FormData).has("keep_metadata")).toBe(false);
      await call(true);
      expect((fetchMock.mock.lastCall?.[1]?.body as FormData).get("keep_metadata")).toBe("true");
    }
  });
});
