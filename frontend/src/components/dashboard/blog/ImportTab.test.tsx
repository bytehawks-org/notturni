import { screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { ImportTab } from "@/components/dashboard/blog/ImportTab";
import { renderWithIntl } from "@/test/render";

const notify = vi.hoisted(() => vi.fn());
vi.mock("@/components/ui/Toast", () => ({ useToast: () => notify }));
// a stable `authFetch`, as in the real provider (a new one per render would reload the list each time)
const auth = vi.hoisted(() => ({ authFetch: (fn: (token: string) => unknown) => Promise.resolve(fn("tok")) }));
vi.mock("@/lib/auth-context", () => ({ useAuth: () => auth }));

const imports = vi.hoisted(() => ({
  list: vi.fn(),
  preview: vi.fn(),
  create: vi.fn(),
  get: vi.fn(),
}));

vi.mock("@/lib/api", () => {
  class ApiClientError extends Error {
    status: number;
    constructor(status: number, message: string) {
      super(message);
      this.status = status;
    }
  }
  return { ApiClientError, api: { imports } };
});

const job = (over: Record<string, unknown> = {}) => ({
  id: "j1",
  format: "wordpress",
  filename: "export.xml",
  status: "done",
  items_total: 3,
  processed: 3,
  created_count: 2,
  skipped_count: 0,
  failed_count: 1,
  media_imported: 2,
  media_failed: 0,
  errors: [{ index: 2, title: "Rotto", error: "Contenuto senza titolo." }],
  error: null,
  mapping: {},
  options: {},
  created_at: "2026-01-01T00:00:00Z",
  started_at: null,
  finished_at: null,
  ...over,
});

beforeEach(() => {
  Object.values(imports).forEach((f) => f.mockReset());
  notify.mockReset();
});

describe("ImportTab", () => {
  it("lists the imports with their counts and item errors", async () => {
    imports.list.mockResolvedValue([job()]);
    renderWithIntl(<ImportTab blogSlug="foo" />);
    expect(await screen.findByText(/export\.xml/)).toBeInTheDocument();
    expect(screen.getByText(/3\/3 read · 2 created · 0 skipped · 1 with errors/)).toBeInTheDocument();
    expect(screen.getByText("1 item not imported")).toBeInTheDocument();
    expect(screen.getByText(/Rotto: Contenuto senza titolo\./)).toBeInTheDocument();
  });

  it("says the module is off when the routes are missing", async () => {
    const { ApiClientError } = await import("@/lib/api");
    imports.list.mockRejectedValue(new (ApiClientError as unknown as new (s: number, m: string) => Error)(404, "x"));
    renderWithIntl(<ImportTab blogSlug="foo" />);
    expect(await screen.findByText(/import module off/)).toBeInTheDocument();
  });

  it("previews a WordPress file, then starts the import with the options", async () => {
    imports.list.mockResolvedValue([]);
    imports.preview.mockResolvedValue({
      format: "wordpress",
      total: 2,
      fields: [],
      mapping: null,
      warnings: [],
      items: [
        { title: "Primo", slug: "primo", status: "published", published_at: null, tags: ["mare"], category: "Viaggi", cover_image: null, excerpt: "Ciao" },
      ],
    });
    imports.create.mockResolvedValue(job({ status: "queued", processed: 0, created_count: 0, failed_count: 0, errors: [] }));
    const user = userEvent.setup();
    renderWithIntl(<ImportTab blogSlug="foo" />);
    await screen.findByText("No imports.");

    const start = screen.getByRole("button", { name: "Start the import" });
    expect(start).toBeDisabled();
    await user.upload(screen.getByLabelText("Export file"), new File(["<rss/>"], "export.xml", { type: "text/xml" }));
    await user.click(screen.getByRole("radio", { name: "All as drafts" }));
    await user.click(screen.getByRole("button", { name: "Preview" }));

    expect(await screen.findByText(/2 items in the file/)).toBeInTheDocument();
    expect(screen.getByText("Primo")).toBeInTheDocument();
    expect(screen.getByText("#mare")).toBeInTheDocument();
    const sent = imports.preview.mock.calls[0][2];
    expect(sent.format).toBe("wordpress");
    expect(sent.mapping).toBeNull();
    expect(sent.options).toMatchObject({ status: "draft", on_conflict: "skip", import_media: true, include_pages: false });

    await user.click(start);
    await waitFor(() => expect(imports.create).toHaveBeenCalledTimes(1));
    expect(notify).toHaveBeenCalledWith("Import started.");
    expect(await screen.findByText("Queued")).toBeInTheDocument();
    // one active import per Space: start stays off while it runs
    expect(screen.getByText(/An import is running/)).toBeInTheDocument();
  });

  it("builds the mapping of a CSV file from the fields of the preview", async () => {
    imports.list.mockResolvedValue([]);
    imports.preview
      .mockResolvedValueOnce({ format: "csv", total: 4, fields: ["titolo", "testo", "intro"], mapping: null, warnings: ["Associa i campi"], items: [] })
      .mockResolvedValueOnce({
        format: "csv",
        total: 4,
        fields: ["titolo", "testo", "intro"],
        mapping: { title: "titolo", content: ["intro", "testo"] },
        warnings: [],
        items: [{ title: "Uno", slug: null, status: "draft", published_at: null, tags: [], category: null, cover_image: null, excerpt: "" }],
      });
    imports.create.mockResolvedValue(job({ format: "csv", status: "queued" }));
    const user = userEvent.setup();
    renderWithIntl(<ImportTab blogSlug="foo" />);
    await screen.findByText("No imports.");

    await user.selectOptions(screen.getByLabelText("Format"), "csv");
    await user.upload(screen.getByLabelText("Export file"), new File(["titolo;testo"], "dati.csv", { type: "text/csv" }));
    await user.click(screen.getByRole("button", { name: "Preview" }));
    expect(await screen.findByText("Associa i campi")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Start the import" })).toBeDisabled();

    await user.selectOptions(screen.getByLabelText("Title 1"), "titolo");
    await user.selectOptions(screen.getByLabelText("Text 1"), "intro");
    await user.click(screen.getByRole("button", { name: "+ field" }));
    await user.selectOptions(screen.getByLabelText("Text 2"), "testo");
    await user.click(screen.getByRole("button", { name: "Update the preview" }));

    await screen.findByText("Uno");
    expect(imports.preview.mock.calls[1][2].mapping).toEqual({ title: "titolo", content: ["intro", "testo"] });
    expect(imports.preview.mock.calls[1][2].options).toMatchObject({ content_format: "html" });
    await user.click(screen.getByRole("button", { name: "Start the import" }));
    await waitFor(() => expect(imports.create).toHaveBeenCalledTimes(1));
    expect(imports.create.mock.calls[0][2].mapping).toEqual({ title: "titolo", content: ["intro", "testo"] });
  });
});
