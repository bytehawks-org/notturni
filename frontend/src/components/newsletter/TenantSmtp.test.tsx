import { fireEvent, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { NewsletterTab } from "@/components/dashboard/blog/NewsletterTab";
import { BlogSmtpCard, CustomSmtpToggle, PersonalSmtpCard, PlaintextSmtpToggle } from "@/components/newsletter/TenantSmtp";
import type { TenantSmtpSettings } from "@/lib/types";
import { renderWithIntl } from "@/test/render";

const state = vi.hoisted(() => ({ role: "super_admin", isSolo: false }));
vi.mock("@/components/ui/Toast", () => ({ useToast: () => vi.fn() }));
vi.mock("@/components/SiteConfigProvider", () => ({ useModule: () => true, useModules: () => () => true, useSiteFlags: () => ({ isSolo: state.isSolo }) }));
vi.mock("@/components/dashboard/blog/NewsletterCampaignModal", () => ({ NewsletterCampaignModal: () => null }));
vi.mock("@/lib/auth-context", () => ({
  useAuth: () => ({
    user: { platform_role: state.role },
    authFetch: (fn: (token: string) => unknown) => Promise.resolve(fn("tok")),
  }),
}));

const api = vi.hoisted(() => {
  const endpoint = () => ({ get: vi.fn(), save: vi.fn(), test: vi.fn(), remove: vi.fn() });
  return { blog: endpoint(), me: endpoint(), blogStats: vi.fn(), blogCampaigns: vi.fn() };
});
vi.mock("@/lib/api", () => ({
  ApiClientError: class extends Error {},
  api: {
    newsletter: {
      blogSmtp: () => api.blog,
      mySmtp: api.me,
      blogStats: api.blogStats,
      blogCampaigns: api.blogCampaigns,
    },
  },
}));

function view(changes: Partial<TenantSmtpSettings> = {}): TenantSmtpSettings {
  return {
    configured: true,
    stale: false,
    allowed: true,
    plaintext_allowed: false,
    host: "smtp.example.com",
    port: 587,
    security: "starttls",
    user: "mailer",
    from: "no-reply@example.com",
    password_set: true,
    can_save: true,
    problem: null,
    updated_at: "2026-01-01T10:00:00Z",
    ...changes,
  };
}

const empty = (changes: Partial<TenantSmtpSettings> = {}) =>
  view({ configured: false, host: null, port: null, security: null, user: null, from: null, password_set: false, updated_at: null, ...changes });

const click = (name: string) => fireEvent.click(screen.getByRole("button", { name }));

beforeEach(() => {
  state.role = "super_admin";
  state.isSolo = false;
  for (const endpoint of [api.blog, api.me]) {
    endpoint.get.mockReset().mockResolvedValue(view());
    endpoint.save.mockReset().mockResolvedValue(view());
    endpoint.test.mockReset().mockResolvedValue({ ok: true, error: null });
    endpoint.remove.mockReset().mockResolvedValue(undefined);
  }
  api.blogStats.mockReset().mockResolvedValue({ pending: 0, confirmed: 0, unsubscribed: 0 });
  api.blogCampaigns.mockReset().mockResolvedValue([]);
});

const settings = {
  newsletter_auto_notify_enabled: true,
  newsletter_sender_name: null,
  newsletter_banner_url: null,
  newsletter_banner_alt_text: "",
};

describe("NewsletterTab", () => {
  it("shows a co-author no SMTP card and makes no SMTP request", async () => {
    renderWithIntl(<NewsletterTab blogSlug="demo" isOwner={false} initialSettings={settings} />);
    await screen.findByText("No campaign sent yet.");
    expect(screen.queryByLabelText("Host")).toBeNull();
    expect(api.blog.get).not.toHaveBeenCalled();
    expect(api.me.get).not.toHaveBeenCalled();
  });

  it("shows the owner the card", async () => {
    renderWithIntl(<NewsletterTab blogSlug="demo" isOwner initialSettings={settings} />);
    expect(await screen.findByLabelText("Host")).toBeInTheDocument();
  });
});

describe("BlogSmtpCard", () => {
  it("never prefills the password and shows the processor notice", async () => {
    renderWithIntl(<BlogSmtpCard blogSlug="demo" />);
    expect(await screen.findByLabelText("Password")).toHaveValue("");
    expect(screen.getByText(/processes subscriber data on your behalf/)).toBeInTheDocument();
    expect(screen.getByText(/Account email keeps using the site SMTP/)).toBeInTheDocument();
    expect(screen.queryByRole("radio", { name: "None" })).toBeNull();
  });

  it("empties the password after a save", async () => {
    renderWithIntl(<BlogSmtpCard blogSlug="demo" />);
    fireEvent.change(await screen.findByLabelText("Password"), { target: { value: "synthetic-secret" } });
    click("Save SMTP settings");
    await waitFor(() => expect(screen.getByLabelText("Password")).toHaveValue(""));
    expect(api.blog.save.mock.calls[0][1].password).toBe("synthetic-secret");
  });

  it.each([
    [view(), empty(), "In use: blog SMTP"],
    [empty(), view(), "In use: your personal SMTP"],
    [empty(), empty(), "In use: site SMTP"],
    [view({ problem: "secrets_unreadable" }), view(), "Sending fails: blog SMTP"],
    [empty(), view({ problem: "invalid_data", host: null }), "Sending fails: your personal SMTP"],
    [view({ allowed: false }), view({ allowed: false }), "In use: site SMTP"],
  ])("shows the level in use (case %#)", async (blog, me, badge) => {
    api.blog.get.mockResolvedValue(blog);
    api.me.get.mockResolvedValue(me);
    renderWithIntl(<BlogSmtpCard blogSlug="demo" />);
    expect(await screen.findByText(badge)).toBeInTheDocument();
  });

  it("offers to replace or delete stale settings", async () => {
    api.blog.get.mockResolvedValue(empty({ stale: true }));
    renderWithIntl(<BlogSmtpCard blogSlug="demo" />);
    expect(await screen.findByText(/previous owner/)).toBeInTheDocument();
    expect(await screen.findByRole("button", { name: "Delete SMTP settings" })).toBeEnabled();
    expect(screen.getByRole("button", { name: "Save SMTP settings" })).toBeEnabled();
  });

  it("is hidden when disabled with nothing saved", async () => {
    api.blog.get.mockResolvedValue(empty({ allowed: false, can_save: false }));
    const { container } = renderWithIntl(<BlogSmtpCard blogSlug="demo" />);
    await waitFor(() => expect(api.blog.get).toHaveBeenCalled());
    expect(container).toBeEmptyDOMElement();
  });

  it("keeps only delete when disabled with saved settings, then hides", async () => {
    api.blog.get.mockResolvedValue(view({ allowed: false, can_save: false }));
    const { container } = renderWithIntl(<BlogSmtpCard blogSlug="demo" />);
    await screen.findByLabelText("Host");
    expect(screen.getByRole("button", { name: "Save SMTP settings" })).toBeDisabled();
    expect(screen.getByRole("button", { name: "Send test email" })).toBeDisabled();
    api.blog.get.mockResolvedValue(empty({ allowed: false, can_save: false }));
    click("Delete SMTP settings");
    fireEvent.change(screen.getByPlaceholderText("smtp.example.com"), { target: { value: "smtp.example.com" } });
    fireEvent.click(screen.getAllByRole("button", { name: "Delete SMTP settings" }).at(-1)!);
    await waitFor(() => expect(container).toBeEmptyDOMElement());
    expect(api.blog.remove).toHaveBeenCalledTimes(1);
  });
});

describe("plaintext SMTP", () => {
  it("offers None with the warning only when allowed", async () => {
    api.me.get.mockResolvedValue(view({ plaintext_allowed: true }));
    renderWithIntl(<PersonalSmtpCard />);
    fireEvent.click(await screen.findByRole("radio", { name: "None" }));
    expect(screen.getByText(/travel in clear text/)).toBeInTheDocument();
  });

  it("reports saved plaintext settings as failing when no longer allowed", async () => {
    api.blog.get.mockResolvedValue(view({ security: "none" }));
    renderWithIntl(<BlogSmtpCard blogSlug="demo" />);
    expect(await screen.findByText("Sending fails: blog SMTP")).toBeInTheDocument();
    expect(screen.getByText(/platform no longer allows it/)).toBeInTheDocument();
    expect(screen.queryByRole("radio", { name: "None" })).toBeNull();
    click("Save SMTP settings");
    await waitFor(() => expect(api.blog.save).toHaveBeenCalled());
    expect(api.blog.save.mock.calls[0][1].security).toBe("starttls");
  });

  it.each([false, true])("lets a super admin change the switch (solo %s)", (isSolo) => {
    state.isSolo = isSolo;
    const onChange = vi.fn().mockResolvedValue(undefined);
    renderWithIntl(<PlaintextSmtpToggle allowed={false} onChange={onChange} />);
    fireEvent.click(screen.getByRole("switch", { name: "Allow SMTP without encryption" }));
    expect(onChange).toHaveBeenCalledWith(true);
  });

  it("hides the switch from other roles", () => {
    state.role = "admin";
    const { container } = renderWithIntl(<PlaintextSmtpToggle allowed onChange={vi.fn()} />);
    expect(container).toBeEmptyDOMElement();
  });
});

describe("PersonalSmtpCard", () => {
  it("uses the profile endpoint without a level badge", async () => {
    renderWithIntl(<PersonalSmtpCard />);
    expect(await screen.findByLabelText("Password")).toHaveValue("");
    expect(screen.queryByText(/In use:/)).toBeNull();
    expect(api.blog.get).not.toHaveBeenCalled();
  });
});

describe("CustomSmtpToggle", () => {
  it("lets a platform super admin change the switch", () => {
    const onChange = vi.fn().mockResolvedValue(undefined);
    renderWithIntl(<CustomSmtpToggle allowed={false} onChange={onChange} />);
    expect(screen.getByRole("switch")).toHaveAttribute("aria-checked", "false");
    fireEvent.click(screen.getByRole("switch"));
    expect(onChange).toHaveBeenCalledWith(true);
  });

  it.each([
    ["admin", false],
    ["super_admin", true],
  ])("renders nothing for role %s, solo %s", (role, isSolo) => {
    state.role = role;
    state.isSolo = isSolo;
    const { container } = renderWithIntl(<CustomSmtpToggle allowed onChange={vi.fn()} />);
    expect(container).toBeEmptyDOMElement();
  });
});
