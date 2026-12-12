import { screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { CustomFieldsTab, suggestKey } from "@/components/dashboard/blog/CustomFieldsTab";
import { renderWithIntl } from "@/test/render";

const notify = vi.hoisted(() => vi.fn());
vi.mock("@/components/ui/Toast", () => ({ useToast: () => notify }));
const auth = vi.hoisted(() => ({ authFetch: (fn: (token: string) => unknown) => Promise.resolve(fn("tok")) }));
vi.mock("@/lib/auth-context", () => ({ useAuth: () => auth }));

const cfApi = vi.hoisted(() => ({ list: vi.fn(), create: vi.fn(), update: vi.fn(), remove: vi.fn(), values: vi.fn() }));

vi.mock("@/lib/api", () => {
  class ApiClientError extends Error {
    status: number;
    constructor(status: number, message: string) {
      super(message);
      this.status = status;
    }
  }
  return { ApiClientError, api: { customFields: cfApi } };
});

const field = (over: Record<string, unknown> = {}) => ({
  id: "f1",
  key: "luogo",
  label: "Luogo",
  field_type: "text",
  options: [],
  help: "",
  public: true,
  position: 0,
  created_at: "2026-01-01T00:00:00Z",
  updated_at: "2026-01-01T00:00:00Z",
  ...over,
});

beforeEach(() => {
  Object.values(cfApi).forEach((f) => f.mockReset());
  notify.mockReset();
});

describe("suggestKey", () => {
  it("turns a label into a valid key", () => {
    expect(suggestKey("Città d'origine")).toBe("citta_d_origine");
    expect(suggestKey("2 Voto finale!")).toBe("voto_finale");
  });
});

describe("CustomFieldsTab", () => {
  it("lists the fields and creates a choice field with the key from the label", async () => {
    cfApi.list.mockResolvedValue([field(), field({ id: "f2", key: "voto", label: "Voto", field_type: "number", public: false, position: 1 })]);
    cfApi.create.mockImplementation((_t, _s, input) => Promise.resolve(field({ id: "f3", ...input })));
    renderWithIntl(<CustomFieldsTab blogSlug="diario" />);
    expect(await screen.findByText("Luogo")).toBeInTheDocument();
    expect(screen.getByText(/Number · private/)).toBeInTheDocument();

    await userEvent.type(screen.getByLabelText("Label"), "Umore del giorno");
    expect(screen.getByLabelText("Key")).toHaveValue("umore_del_giorno");
    await userEvent.selectOptions(screen.getByLabelText("Type"), "select");
    await userEvent.type(screen.getByLabelText("Choices"), "felice{enter} {enter}triste");
    await userEvent.click(screen.getByRole("button", { name: "Add field" }));
    await waitFor(() =>
      expect(cfApi.create).toHaveBeenCalledWith("tok", "diario", {
        key: "umore_del_giorno",
        label: "Umore del giorno",
        field_type: "select",
        help: "",
        public: true,
        options: ["felice", "triste"],
      })
    );
    expect(await screen.findByText("Umore del giorno")).toBeInTheDocument();
    expect(notify).toHaveBeenCalledWith("Field added.");
  });

  it("edits a field without changing key and type, and moves it", async () => {
    cfApi.list.mockResolvedValue([field(), field({ id: "f2", key: "voto", label: "Voto", position: 1 })]);
    cfApi.update.mockImplementation((_t, _s, id, input) => Promise.resolve(field({ id, ...input, label: id === "f1" ? "Posto" : "Voto" })));
    renderWithIntl(<CustomFieldsTab blogSlug="diario" />);
    await userEvent.click((await screen.findAllByRole("button", { name: "Edit" }))[0]);
    expect(screen.getByLabelText("Key")).toBeDisabled();
    expect(screen.getByLabelText("Type")).toBeDisabled();
    const label = screen.getByLabelText("Label");
    await userEvent.clear(label);
    await userEvent.type(label, "Posto");
    await userEvent.click(screen.getByRole("button", { name: "Save" }));
    await waitFor(() => expect(cfApi.update).toHaveBeenCalledWith("tok", "diario", "f1", { label: "Posto", help: "", public: true }));

    cfApi.update.mockClear();
    await userEvent.click(screen.getByRole("button", { name: "Move “Voto” up" }));
    await waitFor(() => expect(cfApi.update).toHaveBeenCalledTimes(2));
    expect(cfApi.update).toHaveBeenCalledWith("tok", "diario", "f2", { position: 0 });
    expect(cfApi.update).toHaveBeenCalledWith("tok", "diario", "f1", { position: 1 });
  });

  it("says when the module is off", async () => {
    const { ApiClientError } = await import("@/lib/api");
    cfApi.list.mockRejectedValue(new (ApiClientError as unknown as new (s: number, m: string) => Error)(404, "nf"));
    renderWithIntl(<CustomFieldsTab blogSlug="diario" />);
    expect(await screen.findByText("Custom fields are not enabled on this platform.")).toBeInTheDocument();
  });
});
