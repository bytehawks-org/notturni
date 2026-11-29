import { act, fireEvent, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { AdminStorageCard, STORAGE_REREAD_DELAY_MS } from "@/components/admin/StorageSettingsForm";
import type { AdminStorageSettings } from "@/lib/types";
import { renderWithIntl } from "@/test/render";

const auth = vi.hoisted(() => ({ role: "super_admin" }));
vi.mock("@/components/ui/Toast", () => ({ useToast: () => vi.fn() }));
vi.mock("@/lib/auth-context", () => ({
  useAuth: () => ({
    user: { platform_role: auth.role },
    authFetch: (fn: (token: string) => unknown) => Promise.resolve(fn("tok")),
  }),
}));

const api = vi.hoisted(() => ({
  getStorageSettings: vi.fn(),
  saveStorageSettings: vi.fn(),
  testStorageSettings: vi.fn(),
  deleteStorageSettings: vi.fn(),
}));
vi.mock("@/lib/api", () => ({
  ApiClientError: class extends Error {
    constructor(
      public status: number,
      message: string
    ) {
      super(message);
    }
  },
  api: { admin: api },
}));

function view(changes: Partial<AdminStorageSettings> = {}): AdminStorageSettings {
  return {
    source: "web",
    backend: "s3",
    endpoint_url: "https://s3.example.com",
    region: "eu-example-1",
    access_key_id: "foo",
    public_url: "https://files.example.com",
    bucket_avatars: "avatars",
    bucket_content: "content",
    bucket_audit: "audit",
    secret_set: true,
    can_save: true,
    applied: true,
    objects_present: false,
    problem: null,
    updated_at: "2026-01-01T10:00:00Z",
    warnings: [],
    ...changes,
  };
}

async function renderCard() {
  renderWithIntl(<AdminStorageCard />);
  await screen.findByLabelText("Endpoint URL");
}

const type = (label: string, value: string) => fireEvent.change(screen.getByLabelText(label), { target: { value } });
const click = (name: string) => fireEvent.click(screen.getByRole("button", { name }));
/** Types the confirmation text and presses the dialog button. */
function confirm(name: string) {
  fireEvent.change(screen.getByPlaceholderText("storage"), { target: { value: "storage" } });
  fireEvent.click(screen.getAllByRole("button", { name }).at(-1)!);
}
function save() {
  click("Save storage settings");
  confirm("Save storage settings");
}

beforeEach(() => {
  auth.role = "super_admin";
  api.getStorageSettings.mockReset().mockResolvedValue(view());
  api.saveStorageSettings.mockReset().mockResolvedValue(view());
  api.testStorageSettings.mockReset().mockResolvedValue({ ok: true, error: null, bucket: null, warnings: [] });
  api.deleteStorageSettings.mockReset().mockResolvedValue(undefined);
});

afterEach(() => vi.useRealTimers());

describe("AdminStorageCard", () => {
  it.each(["amministratore", "utente"])("renders nothing and calls nothing for role %s", (role) => {
    auth.role = role;
    const { container } = renderWithIntl(<AdminStorageCard />);
    expect(container).toBeEmptyDOMElement();
    expect(api.getStorageSettings).not.toHaveBeenCalled();
  });

  it("never prefills the secret and shows source and warnings", async () => {
    await renderCard();
    expect(screen.getByLabelText("Secret access key")).toHaveValue("");
    expect(screen.getByText(/A secret is set\./)).toBeInTheDocument();
    expect(screen.getByText("Saved from the web")).toBeInTheDocument();
    expect(screen.getByText(/must allow public read access.*migration is not supported/)).toBeInTheDocument();
  });

  it("explains a local environment backend and offers no reset", async () => {
    api.getStorageSettings.mockResolvedValue(
      view({ source: "env", backend: "localstorage", endpoint_url: null, public_url: "https://example.com/storage" })
    );
    await renderCard();
    expect(screen.getByText("From environment")).toBeInTheDocument();
    expect(screen.getByText(/uses the local filesystem/)).toBeInTheDocument();
    expect(screen.getByLabelText("Public URL")).toHaveValue("");
    expect(screen.queryByRole("button", { name: "Return to environment storage" })).toBeNull();
  });

  it("saves only after confirmation and omits an unchanged secret", async () => {
    await renderCard();
    type("Region", "eu-example-2");
    click("Save storage settings");
    expect(api.saveStorageSettings).not.toHaveBeenCalled();
    click("Keep it");
    expect(api.saveStorageSettings).not.toHaveBeenCalled();
    save();
    await waitFor(() => expect(api.saveStorageSettings).toHaveBeenCalledTimes(1));
    const body = api.saveStorageSettings.mock.calls[0][1];
    expect(body).not.toHaveProperty("secret_access_key");
    expect(body.region).toBe("eu-example-2");
  });

  it("sends a typed secret, empties the field and keeps the warnings after the re-read", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    api.saveStorageSettings.mockResolvedValue(view({ warnings: [{ code: "audit_publicly_readable", bucket: "audit" }] }));
    await renderCard();
    type("Secret access key", "synthetic-secret");
    save();
    await screen.findByText(/audit bucket audit is publicly readable/);
    expect(screen.getByLabelText("Secret access key")).toHaveValue("");
    expect(api.saveStorageSettings.mock.calls[0][1].secret_access_key).toBe("synthetic-secret");
    await act(() => vi.advanceTimersByTimeAsync(STORAGE_REREAD_DELAY_MS));
    expect(api.getStorageSettings).toHaveBeenCalledTimes(2);
    expect(screen.getByText(/is publicly readable/)).toBeInTheDocument();
  });

  it("tests the saved settings with an empty body, the form values when edited", async () => {
    await renderCard();
    click("Test storage");
    await screen.findByText("Storage test passed.");
    expect(api.testStorageSettings.mock.calls[0][1]).toEqual({});

    api.testStorageSettings.mockResolvedValue({ ok: false, error: "write", bucket: "content", warnings: [] });
    type("Region", "eu-example-2");
    click("Test storage");
    await screen.findByText(/write failed\. Bucket: content/);
    expect(api.testStorageSettings.mock.calls[1][1]).toMatchObject({ region: "eu-example-2" });
    expect(api.saveStorageSettings).not.toHaveBeenCalled();
  });

  it("explains a 409 and keeps the API message", async () => {
    const { ApiClientError } = await import("@/lib/api");
    api.saveStorageSettings.mockRejectedValue(new ApiClientError(409, "synthetic refusal"));
    await renderCard();
    save();
    expect(await screen.findByText("synthetic refusal")).toBeInTheDocument();
    expect(screen.getByText(/Operation refused\. Possible causes/)).toBeInTheDocument();
  });

  it("shows other errors without the 409 explanation", async () => {
    const { ApiClientError } = await import("@/lib/api");
    api.saveStorageSettings.mockRejectedValue(new ApiClientError(400, "synthetic API error"));
    await renderCard();
    save();
    expect(await screen.findByText("synthetic API error")).toBeInTheDocument();
    expect(screen.queryByText(/Operation refused/)).toBeNull();
  });

  it("reports state flags and blocks saving without a key", async () => {
    api.getStorageSettings.mockResolvedValue(
      view({ can_save: false, applied: false, objects_present: true, problem: "secrets_unreadable" })
    );
    await renderCard();
    expect(screen.getByText(/NOCT_SECRETS_KEY/)).toBeInTheDocument();
    expect(screen.getByText(/not in use yet/)).toBeInTheDocument();
    expect(screen.getByText(/Stored files already exist/)).toBeInTheDocument();
    expect(screen.getByText(/saved secret cannot be read/)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Save storage settings" })).toBeDisabled();
  });

  it("returns to the environment only after confirmation, then reads again", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    await renderCard();
    api.getStorageSettings.mockResolvedValue(view({ source: "env" }));
    click("Return to environment storage");
    expect(api.deleteStorageSettings).not.toHaveBeenCalled();
    confirm("Return to environment storage");
    await screen.findByText("From environment");
    expect(api.deleteStorageSettings).toHaveBeenCalledTimes(1);
    const reads = api.getStorageSettings.mock.calls.length;
    await act(() => vi.advanceTimersByTimeAsync(STORAGE_REREAD_DELAY_MS));
    expect(api.getStorageSettings).toHaveBeenCalledTimes(reads + 1);
  });
});
