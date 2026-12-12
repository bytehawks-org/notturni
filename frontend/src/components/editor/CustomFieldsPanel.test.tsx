import { screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useEffect, useState } from "react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { CustomFieldsPanel } from "@/components/editor/CustomFieldsPanel";
import type { CustomFieldValues } from "@/lib/types";
import { renderWithIntl } from "@/test/render";

const auth = vi.hoisted(() => ({ authFetch: (fn: (token: string) => unknown) => Promise.resolve(fn("tok")) }));
vi.mock("@/lib/auth-context", () => ({ useAuth: () => auth }));
const cfApi = vi.hoisted(() => ({ list: vi.fn(), values: vi.fn() }));
vi.mock("@/lib/api", () => ({ api: { customFields: cfApi } }));

const f = (key: string, field_type: string, over: Record<string, unknown> = {}) => ({
  id: key,
  key,
  label: key.toUpperCase(),
  field_type,
  options: [],
  help: "",
  public: true,
  position: 0,
  created_at: "",
  updated_at: "",
  ...over,
});

const record = vi.fn();
const latest = () => record.mock.lastCall?.[0] ?? null;
function Harness({ postId }: { postId?: string }) {
  const [value, setValue] = useState<CustomFieldValues | null>(null);
  useEffect(() => record(value), [value]);
  return <CustomFieldsPanel blogSlug="diario" postId={postId} value={value} onChange={setValue} />;
}

beforeEach(() => {
  cfApi.list.mockReset();
  cfApi.values.mockReset();
  record.mockReset();
});

describe("CustomFieldsPanel", () => {
  it("loads the values of a post and edits them by type", async () => {
    cfApi.values.mockResolvedValue({
      fields: [f("luogo", "text"), f("voto", "number", { public: false }), f("finito", "boolean"), f("umore", "select", { options: ["felice", "triste"] })],
      values: { luogo: "Roma", voto: 8, finito: true },
    });
    renderWithIntl(<Harness postId="p1" />);
    expect(await screen.findByLabelText("LUOGO")).toHaveValue("Roma");
    expect(latest()).toEqual({ luogo: "Roma", voto: "8", finito: true, umore: "" });
    expect(screen.getByText("Private")).toBeInTheDocument();
    await userEvent.selectOptions(screen.getByLabelText("UMORE"), "triste");
    await userEvent.selectOptions(screen.getByLabelText("FINITO"), "");
    await waitFor(() => expect(latest()).toEqual({ luogo: "Roma", voto: "8", finito: "", umore: "triste" }));
  });

  it("shows nothing without fields, and the parent leaves the key out", async () => {
    cfApi.list.mockResolvedValue([]);
    const { container } = renderWithIntl(<Harness />);
    await waitFor(() => expect(cfApi.list).toHaveBeenCalledWith("tok", "diario"));
    expect(container).toBeEmptyDOMElement();
    expect(latest()).toBeNull();
  });
});
