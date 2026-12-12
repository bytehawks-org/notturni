import { screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";

import { SnippetManager, exampleTag, type SnippetBackend } from "@/components/snippets/SnippetManager";
import type { SnippetDef } from "@/lib/types";
import { renderWithIntl } from "@/test/render";

const notify = vi.hoisted(() => vi.fn());
vi.mock("@/components/ui/Toast", () => ({ useToast: () => notify }));

const def = (over: Partial<SnippetDef> = {}): SnippetDef => ({
  id: "00000000-0000-0000-0000-000000000000",
  scope: "base",
  name: "latest_posts",
  description: "Latest posts",
  params: [{ name: "limit", description: "", default: "5", required: false }],
  template_html: "",
  template_text: "",
  created_at: null,
  updated_at: null,
  ...over,
});

function backend(over: Partial<SnippetBackend> = {}): SnippetBackend {
  return {
    list: vi.fn().mockResolvedValue({
      base: [def(), def({ name: "field", params: [{ name: "key", description: "", default: null, required: true }] })],
      platform: [],
      space: [def({ id: "s1", scope: "space", name: "firma", params: [], template_html: "<p>Anna</p>" })],
    }),
    create: vi.fn().mockResolvedValue(def({ scope: "space", name: "nuovo" })),
    update: vi.fn().mockResolvedValue(def({ scope: "space", name: "firma" })),
    remove: vi.fn().mockResolvedValue(undefined),
    preview: vi.fn().mockResolvedValue({ snippets: [{ tag: "[[noct:nuovo]]", name: "nuovo", html: "<b>ok</b>", text: "ok", error: null }] }),
    ...over,
  };
}

describe("exampleTag", () => {
  it("shows the required parameters", () => {
    expect(exampleTag(def())).toBe("[[noct:latest_posts]]");
    expect(exampleTag(def({ name: "field", params: [{ name: "key", description: "", default: null, required: true }] }))).toBe(
      "[[noct:field:key]]"
    );
    const two = [
      { name: "url", description: "", default: null, required: true },
      { name: "label", description: "", default: null, required: true },
    ];
    expect(exampleTag(def({ name: "button", params: two }))).toBe("[[noct:button:url=…,label=…]]");
  });
});

describe("SnippetManager", () => {
  it("lists the catalog; only the editable scope has edit buttons", async () => {
    renderWithIntl(<SnippetManager backend={backend()} editable="space" />);
    expect(await screen.findByText("[[noct:latest_posts]]")).toBeInTheDocument();
    expect(screen.getByText("[[noct:field:key]]")).toBeInTheDocument();
    expect(screen.getAllByRole("button", { name: "Edit" })).toHaveLength(1);
  });

  it("read only for the members", async () => {
    renderWithIntl(<SnippetManager backend={backend()} editable={null} />);
    expect(await screen.findByText("[[noct:firma]]")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Edit" })).toBeNull();
    expect(screen.queryByLabelText("Name")).toBeNull();
  });

  it("previews a draft and creates the snippet", async () => {
    const be = backend();
    renderWithIntl(<SnippetManager backend={be} editable="space" />);
    await screen.findByText("[[noct:firma]]");
    await userEvent.type(screen.getByLabelText("Name"), "nuovo");
    await userEvent.type(screen.getByLabelText("HTML template"), "<b>ok</b>");
    await userEvent.click(screen.getByRole("button", { name: "Preview" }));
    await waitFor(() =>
      expect(be.preview).toHaveBeenCalledWith({
        content: "[[noct:nuovo]]",
        draft: { name: "nuovo", params: [], template_html: "<b>ok</b>", template_text: "" },
      })
    );
    expect(await screen.findByTitle("HTML preview of the snippet")).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Create snippet" }));
    await waitFor(() =>
      expect(be.create).toHaveBeenCalledWith({ name: "nuovo", description: "", params: [], template_html: "<b>ok</b>", template_text: "" })
    );
  });

  it("module off: a notice", async () => {
    const { ApiClientError } = await import("@/lib/api");
    const off = backend({ list: vi.fn().mockRejectedValue(new ApiClientError(404, "not found")) });
    renderWithIntl(<SnippetManager backend={off} editable="space" />);
    expect(await screen.findByText("The snippets module is not active on this platform.")).toBeInTheDocument();
  });
});
