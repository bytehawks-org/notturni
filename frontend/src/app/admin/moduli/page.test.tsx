import { screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

import AdminModulesPage, { blockedReason } from "@/app/admin/moduli/page";
import type { ModuleInfo } from "@/lib/types";
import { renderWithIntl } from "@/test/render";

const notify = vi.hoisted(() => vi.fn());
vi.mock("@/components/ui/Toast", () => ({ useToast: () => notify }));
const auth = vi.hoisted(() => ({ authFetch: (fn: (token: string) => unknown) => Promise.resolve(fn("tok")) }));
vi.mock("@/lib/auth-context", () => ({ useAuth: () => auth }));
const modulesApi = vi.hoisted(() => ({ list: vi.fn(), enable: vi.fn(), disable: vi.fn() }));
const experimental = vi.hoisted(() => ({ value: [] as string[] }));
vi.mock("@/lib/experimental", () => ({ useExperimentalFeatures: () => experimental.value }));
vi.mock("@/lib/api", () => ({ ApiClientError: class extends Error {}, api: { admin: { modules: modulesApi } } }));

const mod = (name: string, over: Partial<ModuleInfo> = {}): ModuleInfo => ({
  name,
  version: "0.3.20",
  kind: "optional",
  description: `${name} module`,
  requires: [],
  default_enabled: true,
  enabled: true,
  active: true,
  pending: false,
  error: null,
  required_by: [],
  off_in_solo: false,
  locked: false,
  ...over,
});

beforeEach(() => {
  Object.values(modulesApi).forEach((f) => f.mockReset());
  notify.mockReset();
});

describe("blockedReason", () => {
  it("blocks a switch that the dependencies refuse", () => {
    const fed = mod("federation", { enabled: false, requires: ["users"] });
    const dir = mod("directory", { enabled: false, requires: ["federation"] });
    const all = [mod("users", { kind: "core" }), fed, dir];
    expect(blockedReason(dir, all)).toEqual({ kind: "requires", modules: ["federation"] });
    expect(blockedReason(fed, all)).toBeNull();
    expect(blockedReason(mod("federation", { required_by: ["directory"] }), all)).toEqual({ kind: "requiredBy", modules: ["directory"] });
  });
});

describe("AdminModulesPage", () => {
  it("shows the experimental features read-only, dimmed with the way to switch them on when off", async () => {
    experimental.value = ["wiki"];
    modulesApi.list.mockResolvedValue([mod("wiki")]);
    renderWithIntl(<AdminModulesPage />);
    const docs = (await screen.findByText(/Creation of documentation Spaces/)).closest("li")!;
    expect(docs.className).toContain("opacity-60");
    expect(within(docs).getByText(/NOCT_EXPERIMENTAL_FEATURES/)).toBeInTheDocument();
    expect(within(docs).getByRole("switch")).toBeDisabled();
    const wiki = screen.getByText(/Creation of wiki Spaces/).closest("li")!;
    expect(wiki.className).not.toContain("opacity-60");
    expect(within(wiki).queryByText(/NOCT_EXPERIMENTAL_FEATURES/)).toBeNull();
    experimental.value = [];
  });

  it("shows a module fixed by the server configuration as read-only", async () => {
    modulesApi.list.mockResolvedValue([mod("wiki", { locked: true }), mod("docs")]);
    renderWithIntl(<AdminModulesPage />);
    const row = (await screen.findByText("wiki module")).closest("li")!;
    expect(within(row).getByText(/Fixed by the server configuration/)).toBeInTheDocument();
    expect(within(row).getByRole("switch")).toBeDisabled();
    const other = screen.getByText("docs module").closest("li")!;
    expect(within(other).getByRole("switch")).not.toBeDisabled();
  });

  it("switches an optional module off and lists the core ones read-only", async () => {
    modulesApi.list.mockResolvedValue([mod("users", { kind: "core" }), mod("wiki"), mod("federation", { enabled: false, active: false, required_by: [] })]);
    modulesApi.disable.mockResolvedValue(mod("wiki", { enabled: false, active: false }));
    renderWithIntl(<AdminModulesPage />);
    const row = (await screen.findByText("wiki module")).closest("li")!;
    await userEvent.click(within(row).getByRole("switch"));
    await waitFor(() => expect(modulesApi.disable).toHaveBeenCalledWith("tok", "wiki"));
    expect(notify).toHaveBeenCalledWith("Module wiki switched off.");
    expect(screen.getByText("users")).toBeInTheDocument();
    // two optional modules, plus the two experimental features (read-only)
    expect(screen.getAllByRole("switch")).toHaveLength(4);
  });

  it("disables the switch of a module needed by an active one", async () => {
    modulesApi.list.mockResolvedValue([mod("federation", { required_by: ["directory"] }), mod("directory", { requires: ["federation"] })]);
    renderWithIntl(<AdminModulesPage />);
    const row = (await screen.findByText("federation module")).closest("li")!;
    expect(within(row).getByRole("switch")).toBeDisabled();
    expect(within(row).getByText("To switch it off, first switch off: directory.")).toBeInTheDocument();
  });
});
