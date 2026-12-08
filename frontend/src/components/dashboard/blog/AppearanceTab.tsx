"use client";

import { useTranslations } from "next-intl";
import { useEffect, useState, type KeyboardEvent, type ReactNode } from "react";

import { HOME_VIEWS, blogCardStyle, blogHomeView, blogStreamCount, type HomeView } from "@/lib/blog-home-view";
import { Alert } from "@/components/ui/Alert";
import { Button } from "@/components/ui/Button";
import { Card, CardTitle, SectionLabel } from "@/components/ui/Card";
import { SegmentedControl } from "@/components/ui/Controls";
import { FieldGroup, Label, TextArea } from "@/components/ui/Field";
import { SkeletonRows } from "@/components/ui/States";
import { api } from "@/lib/api";
import { useAuth } from "@/lib/auth-context";
import { contrastRatio, deriveDarkPalette } from "@/lib/contrast";
import { MONOSPACE_FONTS, SANS_SERIF_FONTS, SERIF_FONTS, type BlogConfig } from "@/lib/types";

import { errorMessage } from "./shared";

const FONT_OPTIONS: Record<string, string[]> = {
  heading_font: SERIF_FONTS,
  body_font: SANS_SERIF_FONTS,
  monospace_font: MONOSPACE_FONTS,
};

/** Calm palette presets (saturation below 90%, a backend constraint). */
const PRESETS: { id: string; palette: Record<string, string> }[] = [
  { id: "notturni", palette: { background: "#faf8f4", foreground: "#232220", primary: "#3d6b5e", muted: "#6e675e", border: "#e5dfd5" } },
  { id: "carta", palette: { background: "#f6f1e7", foreground: "#2d2a25", primary: "#8a5a2b", muted: "#8c8273", border: "#e3d9c8" } },
  { id: "ardesia", palette: { background: "#f3f4f6", foreground: "#1f2429", primary: "#3d5a80", muted: "#7b838d", border: "#dfe3e8" } },
  { id: "lavanda", palette: { background: "#f8f6fb", foreground: "#262330", primary: "#6b5b95", muted: "#8a8497", border: "#e6e1ee" } },
];

const BODY_SIZES = ["17", "18", "19"] as const;
const MEASURES = ["narrow", "normal"] as const;
const CARD_STYLES = ["standard", "minimal"] as const;
const STREAM_COUNTS = [5, 10] as const;

/** Appearance tab (mockup 2e). It has a 5-color palette with presets and an AA check,
 * typography from the curated lists, body size, measure and layout, and a live preview.
 * "Generate dark variant" saves `palette_dark`, derived in lib/contrast.ts. */
export function AppearanceTab({ blogSlug, canEdit }: { blogSlug: string; canEdit: boolean }) {
  const { accessToken, authFetch } = useAuth();
  const t = useTranslations("Appearance");
  const tc = useTranslations("Common");
  const [config, setConfig] = useState<BlogConfig | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const [saved, setSaved] = useState(false);
  const [previewDark, setPreviewDark] = useState(false);

  useEffect(() => {
    api.blogs
      .getConfig(blogSlug, accessToken)
      .then(setConfig)
      .catch((err) => setError(errorMessage(err)));
  }, [blogSlug, accessToken]);

  function patch(fn: (prev: BlogConfig) => BlogConfig) {
    setConfig((prev) => fn(prev ?? {}));
    setSaved(false);
  }
  const updatePaletteColor = (key: string, value: string) => patch((p) => ({ ...p, palette: { ...p.palette, [key]: value } }));
  const updateTypography = (key: string, value: string) => patch((p) => ({ ...p, typography: { ...p.typography, [key]: value } }));
  const updateFooter = (key: "column1" | "column2", value: string) =>
    patch((p) => ({ ...p, footer: { ...p.footer, [key]: value } }));

  async function handleSave() {
    if (!config) return;
    setSaving(true);
    setError(null);
    try {
      const updated = await authFetch((token) => api.blogs.updateConfig(token, blogSlug, config));
      setConfig(updated);
      setSaved(true);
    } catch (err) {
      setError(errorMessage(err));
    } finally {
      setSaving(false);
    }
  }

  if (!config) return error ? <Alert kind="error">{error}</Alert> : <SkeletonRows rows={4} />;

  const palette = config.palette ?? {};
  const darkPalette = config.palette_dark;
  const typography = config.typography ?? {};
  const footer = config.footer ?? {};
  const paletteEntries = Object.entries(palette);
  const shown = previewDark && darkPalette ? darkPalette : palette;
  const bg = shown.background ?? (previewDark ? "#18191b" : "#faf8f4");
  const fg = shown.foreground ?? (previewDark ? "#ebe6de" : "#232220");
  const primary = shown.primary ?? (previewDark ? "#83b8a5" : "#3d6b5e");
  const muted = shown.muted ?? (previewDark ? "#968e82" : "#6e675e");
  const textRatio = contrastRatio(fg, bg);
  const primaryRatio = contrastRatio(primary, bg);
  const mutedRatio = contrastRatio(muted, bg);
  const aaOk = (textRatio ?? 0) >= 4.5 && (primaryRatio ?? 0) >= 3 && (mutedRatio ?? 0) >= 3;
  const bodySize = (typography.body_size as string) ?? "18";
  const measure = (typography.measure as string) ?? "normal";
  const homeView = blogHomeView(config);

  /** Writes only `home_view`; `layout` changes only through the list card style. */
  function selectHomeView(view: HomeView) {
    if (canEdit) patch((p) => ({ ...p, home_view: view }));
  }

  /** Radio group keys: arrows move and select, focus follows the selected tile. */
  function handleHomeViewKeyDown(e: KeyboardEvent<HTMLButtonElement>, index: number) {
    let next: number | null = null;
    if (e.key === "ArrowRight" || e.key === "ArrowDown") next = (index + 1) % HOME_VIEWS.length;
    if (e.key === "ArrowLeft" || e.key === "ArrowUp") next = (index - 1 + HOME_VIEWS.length) % HOME_VIEWS.length;
    if (next === null) return;
    e.preventDefault();
    selectHomeView(HOME_VIEWS[next]);
    document.getElementById(`home-view-${HOME_VIEWS[next]}`)?.focus();
  }

  const previewStyle = {
    background: bg,
    color: fg,
    borderColor: shown.border ?? (previewDark ? "#2f2e2b" : "#e5dfd5"),
    fontFamily: `"${typography.body_font ?? "Source Sans 3"}", system-ui, sans-serif`,
    fontSize: `${bodySize}px`,
  } as const;

  return (
    <div className="grid gap-6 xl:grid-cols-[minmax(0,1fr)_360px]">
      <div className="flex flex-col gap-6">
        <Card className="flex flex-col gap-4">
          <div className="flex flex-wrap items-baseline justify-between gap-2">
            <CardTitle>{t("palette")}</CardTitle>
            <span className="text-[13px] text-muted">{t("paletteHint", { count: paletteEntries.length })}</span>
          </div>
          <div className="grid grid-cols-2 gap-2.5 sm:grid-cols-3 lg:grid-cols-5">
            {paletteEntries.map(([key, value]) => (
              <label key={key} htmlFor={`color-${key}`} className="flex cursor-pointer flex-col gap-2 rounded-lg border border-border bg-surface p-2.5">
                <span className="block h-14 rounded-md border border-border" style={{ background: value }} />
                <span className="text-[13px] font-medium text-foreground">{t.has(`color.${key}`) ? t(`color.${key}`) : key}</span>
                <span className="font-mono text-xs text-muted">{value}</span>
                <input
                  id={`color-${key}`}
                  type="color"
                  value={value}
                  disabled={!canEdit}
                  onChange={(e) => updatePaletteColor(key, e.target.value)}
                  className="sr-only"
                />
              </label>
            ))}
          </div>
          <div className="flex flex-wrap items-center gap-3 text-[13px]">
            <span className="text-muted">{t("presets")}</span>
            {PRESETS.map((preset) => (
              <button
                key={preset.id}
                type="button"
                disabled={!canEdit}
                onClick={() => patch((p) => ({ ...p, palette: { ...preset.palette } }))}
                className="flex items-center gap-1.5 rounded-full border border-border px-2.5 py-1 text-muted hover:text-foreground disabled:opacity-50"
              >
                <span className="flex overflow-hidden rounded-full border border-border">
                  {Object.values(preset.palette).map((c) => (
                    <span key={c} className="h-3 w-3" style={{ background: c }} />
                  ))}
                </span>
                {t(`preset.${preset.id}`)}
              </button>
            ))}
            <button
              type="button"
              disabled={!canEdit}
              onClick={() => patch((p) => ({ ...p, palette_dark: deriveDarkPalette(p.palette ?? {}) }))}
              className="rounded-full border border-border px-2.5 py-1 text-muted hover:text-foreground disabled:opacity-50"
            >
              {darkPalette ? t("regenerateDark") : t("generateDark")}
            </button>
            {darkPalette && canEdit && (
              <button
                type="button"
                onClick={() => patch((p) => ({ ...p, palette_dark: undefined }))}
                className="text-muted hover:text-foreground"
              >
                {t("removeDark")}
              </button>
            )}
            <span className={`ml-auto rounded-full px-2 py-0.5 text-xs font-semibold ${aaOk ? "bg-ok/15 text-ok" : "bg-danger/12 text-danger"}`}>
              {t("contrast")} · AA {aaOk ? "✓" : "✗"}
              {textRatio && ` · ${textRatio.toFixed(1)}:1`}
            </span>
          </div>
        </Card>

        <Card className="flex flex-col gap-4">
          <div className="flex items-baseline justify-between">
            <CardTitle>{t("typography")}</CardTitle>
            <span className="text-[13px] text-muted">{t("typographyHint")}</span>
          </div>
          <div className="grid gap-4 sm:grid-cols-2">
            {(["heading_font", "body_font", "monospace_font"] as const).map((key) => (
              <FieldGroup key={key} className="mb-0">
                <Label htmlFor={`font-${key}`}>{t(key)}</Label>
                <select
                  id={`font-${key}`}
                  value={(typography[key] as string) ?? FONT_OPTIONS[key][0]}
                  disabled={!canEdit}
                  onChange={(e) => updateTypography(key, e.target.value)}
                  className="w-full rounded-lg border border-border bg-surface px-3 py-2.5 text-sm text-foreground focus:outline-none focus:border-primary focus:ring-[3px] focus:ring-primary/20"
                >
                  {FONT_OPTIONS[key].map((font) => (
                    <option key={font} value={font}>
                      {font}
                    </option>
                  ))}
                </select>
              </FieldGroup>
            ))}
            <div className="flex flex-col gap-1.5">
              <SectionLabel>{t("bodySize")}</SectionLabel>
              <SegmentedControl
                value={bodySize}
                options={BODY_SIZES.map((s) => ({ value: s, label: s }))}
                onChange={(v) => canEdit && updateTypography("body_size", v)}
              />
            </div>
            <div className="flex flex-col gap-1.5">
              <SectionLabel>{t("measureLabel")}</SectionLabel>
              <SegmentedControl
                value={measure}
                options={MEASURES.map((m) => ({ value: m, label: t(`measure.${m}`) }))}
                onChange={(v) => canEdit && updateTypography("measure", v)}
              />
            </div>
          </div>
        </Card>

        <Card className="flex flex-col gap-4">
          <CardTitle>{t("homeViewTitle")}</CardTitle>
          <div role="radiogroup" aria-label={t("homeViewTitle")} className="grid gap-2.5 sm:grid-cols-2 lg:grid-cols-3">
            {HOME_VIEWS.map((view, index) => {
              const checked = view === homeView;
              return (
                <button
                  key={view}
                  id={`home-view-${view}`}
                  type="button"
                  role="radio"
                  aria-checked={checked}
                  tabIndex={checked ? 0 : -1}
                  disabled={!canEdit}
                  onClick={() => selectHomeView(view)}
                  onKeyDown={(e) => handleHomeViewKeyDown(e, index)}
                  className={`flex flex-col gap-2 rounded-lg border bg-surface p-2.5 text-left focus-visible:outline-none focus-visible:ring-[3px] focus-visible:ring-primary/20 disabled:opacity-50 ${
                    checked ? "border-primary ring-1 ring-primary" : "border-border hover:border-muted"
                  }`}
                >
                  <HomeViewPreview view={view} bg={bg} border={previewStyle.borderColor} primary={primary} muted={muted} />
                  <span className="block text-[13px] font-medium text-foreground">{t(`homeView.${view}`)}</span>
                  <span className="block text-xs text-muted">{t(`homeViewDesc.${view}`)}</span>
                </button>
              );
            })}
          </div>
          {homeView === "list" && (
            <div className="flex max-w-sm flex-col gap-1.5">
              <SectionLabel>{t("cardStyleLabel")}</SectionLabel>
              <SegmentedControl
                value={blogCardStyle(config)}
                options={CARD_STYLES.map((s) => ({ value: s, label: t(`cardStyle.${s}`) }))}
                onChange={(v) => canEdit && patch((p) => ({ ...p, layout: v }))}
              />
            </div>
          )}
          {homeView === "stream" && (
            <div className="flex max-w-sm flex-col gap-1.5">
              <SectionLabel>{t("streamCountLabel")}</SectionLabel>
              <SegmentedControl
                value={String(blogStreamCount(config))}
                options={STREAM_COUNTS.map((n) => ({ value: String(n), label: String(n) }))}
                onChange={(v) => canEdit && patch((p) => ({ ...p, stream_count: Number(v) }))}
              />
            </div>
          )}
        </Card>

        <Card className="flex flex-col gap-4">
          <div className="flex flex-col gap-1">
            <CardTitle>{t("footerOverride")}</CardTitle>
            <span className="text-[13px] text-muted">{t("footerOverrideHint")}</span>
          </div>
          <div className="grid gap-4 sm:grid-cols-2">
            <FieldGroup className="mb-0">
              <Label htmlFor="footer-override-col1">{t("footerOverrideColumn1")}</Label>
              <TextArea
                id="footer-override-col1"
                rows={4}
                maxLength={5000}
                disabled={!canEdit}
                value={(footer.column1 as string) ?? ""}
                onChange={(e) => updateFooter("column1", e.target.value)}
                placeholder={t("footerOverridePlaceholder")}
              />
            </FieldGroup>
            <FieldGroup className="mb-0">
              <Label htmlFor="footer-override-col2">{t("footerOverrideColumn2")}</Label>
              <TextArea
                id="footer-override-col2"
                rows={4}
                maxLength={5000}
                disabled={!canEdit}
                value={(footer.column2 as string) ?? ""}
                onChange={(e) => updateFooter("column2", e.target.value)}
                placeholder={t("footerOverridePlaceholder")}
              />
            </FieldGroup>
          </div>
        </Card>

        {error && <Alert kind="error">{error}</Alert>}
        {saved && <Alert kind="success">{t("saved")}</Alert>}
        {canEdit && (
          <div>
            <Button onClick={handleSave} disabled={saving}>
              {saving ? tc("saving") : t("save")}
            </Button>
          </div>
        )}
      </div>

      <aside className="flex flex-col gap-2">
        <div className="flex items-center justify-between">
          <SectionLabel>{t("preview")}</SectionLabel>
          {darkPalette && (
            <button type="button" onClick={() => setPreviewDark((v) => !v)} className="text-xs text-muted hover:text-foreground">
              {previewDark ? t("previewLight") : t("previewDark")}
            </button>
          )}
        </div>
        <div className="rounded-xl border p-6 leading-[1.6] shadow-soft" style={previewStyle}>
          <div className="mb-4 flex items-center gap-4 border-b pb-3 text-[13px]" style={{ borderColor: previewStyle.borderColor }}>
            <span className="font-semibold" style={{ fontFamily: `"${typography.heading_font ?? "Lora"}", serif` }}>
              {t("previewBlog")}
            </span>
            <span style={{ color: muted }}>{t("previewNav")}</span>
          </div>
          <span className="text-xs uppercase tracking-[.06em]" style={{ color: muted }}>
            {t("previewCategory")}
          </span>
          <h3 className="mt-1 text-[1.6em] font-medium leading-tight" style={{ fontFamily: `"${typography.heading_font ?? "Lora"}", serif` }}>
            {t("previewTitle")}
          </h3>
          <p className={`mt-3 ${measure === "narrow" ? "max-w-[38ch]" : "max-w-[60ch]"}`}>
            {t("previewBody")}{" "}
            <a href="#" onClick={(e) => e.preventDefault()} style={{ color: primary }}>
              {t("previewLink")}
            </a>
            <sup className="ml-0.5 text-[.7em]" style={{ color: primary }}>
              1
            </sup>
          </p>
          <p className="mt-4 text-[.85em]" style={{ color: muted }}>
            1. {t("previewNote")}
          </p>
          <code
            className="mt-3 block rounded px-2 py-1 text-[.8em]"
            style={{ fontFamily: `"${typography.monospace_font ?? "JetBrains Mono"}", monospace`, background: "color-mix(in srgb, currentColor 8%, transparent)" }}
          >
            {t("previewCode")}
          </code>
        </div>
        <span className="text-xs text-muted">{darkPalette ? t("previewHintDark") : t("previewHint")}</span>
      </aside>
    </div>
  );
}

/** Schematic preview of a home view for the tile in the "Home dello spazio" card.
 * Pure boxes, no images. Colors come from the live preview (`bg`, `border`,
 * `primary`, `muted`). The sidebar strip on the right is part of every view. */
function HomeViewPreview({
  view,
  bg,
  border,
  primary,
  muted,
}: {
  view: HomeView;
  bg: string;
  border: string;
  primary: string;
  muted: string;
}) {
  const bar = (key: string, w: string, h: string, color: string) => (
    <span key={key} className={`block rounded-sm ${w} ${h}`} style={{ background: color }} />
  );
  const thumb = (key: string, h: string) => (
    <span key={key} className={`block shrink-0 rounded-sm ${h}`} style={{ background: muted, opacity: 0.25 }} />
  );

  let main: ReactNode;
  if (view === "list") {
    main = (
      <span className="flex flex-1 flex-col justify-between">
        {[0, 1, 2].map((i) => (
          <span key={i} className="flex gap-1.5">
            {thumb(`th${i}`, "h-6 w-6")}
            <span className="flex flex-1 flex-col gap-0.5 pt-0.5">
              {bar("t", "w-3/4", "h-1", primary)}
              {bar("a", "w-full", "h-0.5", muted)}
              {bar("b", "w-5/6", "h-0.5", muted)}
            </span>
          </span>
        ))}
      </span>
    );
  } else if (view === "masonry") {
    const columns = [
      ["h-10", "h-6"],
      ["h-6", "h-10"],
      ["h-8", "h-7"],
    ];
    main = (
      <span className="flex flex-1 gap-1">
        {columns.map((col, c) => (
          <span key={c} className="flex flex-1 flex-col gap-1">
            {col.map((h, i) => (
              <span key={i} className={`flex flex-col gap-0.5 rounded-sm border p-1 ${h}`} style={{ borderColor: border }}>
                {bar("t", "w-3/4", "h-0.5", primary)}
                {bar("a", "w-full", "h-0.5", muted)}
              </span>
            ))}
          </span>
        ))}
      </span>
    );
  } else if (view === "stream") {
    const lines = ["w-full", "w-full", "w-5/6", "w-full", "w-11/12", "w-full", "w-4/5", "w-full", "w-3/4"];
    main = (
      <span className="flex flex-1 flex-col gap-1 rounded-sm border p-1.5" style={{ borderColor: border }}>
        {bar("t", "w-3/4", "h-1", primary)}
        {lines.map((w, i) => bar(`l${i}`, w, "h-0.5", muted))}
      </span>
    );
  } else if (view === "featured") {
    main = (
      <span className="flex flex-1 flex-col gap-1">
        <span className="flex flex-col gap-1 rounded-sm border p-1" style={{ borderColor: border }}>
          {thumb("hero", "h-6 w-full")}
          {bar("t", "w-2/3", "h-1", primary)}
        </span>
        {["w-full", "w-4/5", "w-3/5"].map((w, i) => bar(`r${i}`, w, "h-0.5", muted))}
      </span>
    );
  } else {
    main = (
      <span className="flex flex-1 flex-col gap-1">
        {bar("y1", "w-1/4", "h-1", primary)}
        {[0, 1, 2, 3].map((i) => (
          <span key={i} className="flex items-center justify-between gap-1">
            {bar(`t${i}`, "w-2/3", "h-0.5", muted)}
            {bar(`d${i}`, "w-1/6", "h-0.5", muted)}
          </span>
        ))}
        {bar("y2", "w-1/4", "h-1", primary)}
      </span>
    );
  }

  const aside =
    view === "stream" ? (
      <span className="flex w-[24%] shrink-0 flex-col gap-1 border-l pl-1.5 pt-0.5" style={{ borderColor: border }}>
        {["w-full", "w-3/4", "w-full", "w-1/2"].map((w, i) => bar(`s${i}`, w, "h-0.5", muted))}
      </span>
    ) : (
      <span className="w-[10%] shrink-0 border-l" style={{ borderColor: border }} />
    );

  return (
    <span className="flex h-[90px] w-full gap-1.5 overflow-hidden rounded-md border p-1.5" style={{ background: bg, borderColor: border }}>
      {main}
      {aside}
    </span>
  );
}
