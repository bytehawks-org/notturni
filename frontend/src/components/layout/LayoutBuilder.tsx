"use client";

import { useTranslations } from "next-intl";
import { useCallback, useEffect, useMemo, useRef, useState, type DragEvent, type ReactNode } from "react";

import { Alert } from "@/components/ui/Alert";
import { Button } from "@/components/ui/Button";
import { Card, CardTitle } from "@/components/ui/Card";
import { FieldGroup, FieldHelp, Input, Label, TextArea } from "@/components/ui/Field";
import { SkeletonRows } from "@/components/ui/States";
import { useToast } from "@/components/ui/Toast";
import { ApiClientError } from "@/lib/api";
import {
  PLATFORM_VIEWS,
  SPACE_VIEWS,
  allBlocks,
  blockType,
  cannotAdd,
  checkLayout,
  cloneBlock,
  defaultLayout,
  listAt,
  move,
  newBlock,
  pagesFor,
  replaceBlock,
  resizeColumns,
  typesFor,
  withList,
  type LayoutPage,
  type ListPath,
} from "@/lib/layout";
import type { LayoutBlock, LayoutOwner, LayoutPreview, LayoutResponse, PageLayout } from "@/lib/types";

/** Calls of the builder, bound to a Space or to the platform, for one page. */
export interface LayoutBackend {
  get: (page: LayoutPage) => Promise<LayoutResponse>;
  save: (page: LayoutPage, layout: PageLayout) => Promise<LayoutResponse>;
  reset: (page: LayoutPage) => Promise<void>;
  preview: (page: LayoutPage, layout: PageLayout) => Promise<LayoutPreview>;
}

/** Address of a page with the draft `token` (`?layout_preview=`), or without it (`token` null).
 * `sample` is the tag or category shown by the `tag` and `category` pages. */
export type PreviewHref = (page: LayoutPage, token: string | null, sample: string) => string;

/** Adds the preview token to an address. */
export function withPreview(href: string, token: string | null): string {
  if (!token) return href;
  return `${href}${href.includes("?") ? "&" : "?"}layout_preview=${token}`;
}

/** The pages of the owner, one tab each, and the builder of the selected page. */
export function LayoutPages({
  owner,
  backend,
  href,
  notice,
}: {
  owner: LayoutOwner;
  backend: LayoutBackend;
  href: PreviewHref;
  notice?: ReactNode;
}) {
  const t = useTranslations("Layouts");
  const [page, setPage] = useState<LayoutPage>("home");
  return (
    <div className="flex flex-col gap-4">
      <div role="tablist" aria-label={t("pagesLabel")} className="flex flex-wrap gap-1 border-b border-border">
        {pagesFor(owner).map((p) => (
          <button
            key={p}
            type="button"
            role="tab"
            aria-selected={page === p}
            onClick={() => setPage(p)}
            className={`-mb-px border-b-2 px-3 py-2 text-sm ${page === p ? "border-primary font-medium text-foreground" : "border-transparent text-muted hover:text-foreground"}`}
          >
            {t(`pages.${p}.name`)}
          </button>
        ))}
      </div>
      <p className="text-[13px] text-muted">{t(`pages.${page}.help`)}</p>
      <LayoutBuilder key={page} owner={owner} page={page} backend={backend} href={href} notice={page === "home" ? notice : undefined} />
    </div>
  );
}

const selectClass =
  "w-full rounded-lg border border-border bg-surface px-3 py-2.5 text-sm text-foreground focus:outline-none focus:border-primary focus:ring-[3px] focus:ring-primary/20";

function errorText(err: unknown, fallback: string): string {
  return err instanceof ApiClientError ? err.message : fallback;
}

/** Visual builder of a page: blocks in a main and a side column, ordered by drag and drop or with
 * the arrow buttons, options per block, a wireframe and a live preview of the page. Saving replaces
 * the default page; "Ripristina" goes back to it. */
export function LayoutBuilder({
  owner,
  page = "home",
  backend,
  href,
  notice,
}: {
  owner: LayoutOwner;
  page?: LayoutPage;
  backend: LayoutBackend;
  href: PreviewHref;
  notice?: ReactNode;
}) {
  const t = useTranslations("Layouts");
  const tc = useTranslations("Common");
  const toast = useToast();
  const [loading, setLoading] = useState(true);
  const [loadError, setLoadError] = useState<string | null>(null);
  const [saved, setSaved] = useState<PageLayout | null>(null);
  const [layout, setLayout] = useState<PageLayout | null>(null);
  const [selected, setSelected] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [drag, setDrag] = useState<{ path: ListPath; index: number } | null>(null);
  const [sample, setSample] = useState("");
  const viewHref = href(page, null, sample);

  const load = useCallback(() => {
    backend
      .get(page)
      .then((res) => {
        setSaved(res.layout);
        setLayout(res.layout);
      })
      .catch((err) => {
        const unavailable = err instanceof ApiClientError && err.status === 404;
        setLoadError(unavailable ? t("unavailable") : errorText(err, t("loadError")));
      })
      .finally(() => setLoading(false));
  }, [backend, page, t]);
  useEffect(load, [load]);

  const dirty = useMemo(() => JSON.stringify(layout) !== JSON.stringify(saved), [layout, saved]);
  const label = (type: string) => (blockType(type) ? t(`types.${type}.name`) : type);

  if (loading) return <SkeletonRows rows={4} />;
  if (loadError) return <Alert kind="error">{loadError}</Alert>;

  const update = (next: PageLayout) => {
    setLayout(next);
    setError(null);
  };

  const save = async () => {
    if (!layout) return;
    const problem = checkLayout(layout, page);
    if (problem) {
      setError(t(`errors.${problem.key}`));
      if (problem.block) setSelected(problem.block);
      return;
    }
    setBusy(true);
    setError(null);
    try {
      const res = await backend.save(page, layout);
      setSaved(res.layout);
      setLayout(res.layout);
      toast(t("saved"));
    } catch (err) {
      setError(errorText(err, t("saveError")));
    } finally {
      setBusy(false);
    }
  };

  const reset = async () => {
    if (saved && !window.confirm(t("confirmReset"))) return;
    if (!saved) {
      setLayout(null);
      return;
    }
    setBusy(true);
    try {
      await backend.reset(page);
      setSaved(null);
      setLayout(null);
      setSelected(null);
      toast(t("resetDone"));
    } catch (err) {
      setError(errorText(err, t("saveError")));
    } finally {
      setBusy(false);
    }
  };

  if (!layout) {
    return (
      <div className="flex flex-col gap-4">
        {notice}
        <Card>
          <CardTitle>{t("title")}</CardTitle>
          <p className="text-sm text-muted">{t("defaultInUse")}</p>
          <div className="mt-4 flex flex-wrap gap-2">
            <Button onClick={() => update(defaultLayout(owner, page))}>{t("startFromDefault")}</Button>
            <Button
              variant="secondary"
              onClick={() => update({ main: [newBlock({ main: [], aside: [] }, page === "home" ? "text" : "content")], aside: [] })}
            >
              {t("startEmpty")}
            </Button>
            {page !== "newsletter" && (
              <a href={viewHref} target="_blank" rel="noopener" className="self-center text-sm text-primary no-underline hover:underline">
                {t("viewPage")}
              </a>
            )}
          </div>
        </Card>
      </div>
    );
  }

  const onDrop = (path: ListPath, index: number) => (e: DragEvent) => {
    e.preventDefault();
    if (!drag || drag.path !== path) return setDrag(null);
    update(withList(layout, path, move(listAt(layout, path), drag.index, index)));
    setDrag(null);
  };

  const renderList = (path: ListPath, region: "main" | "aside", column?: boolean): ReactNode => {
    const list = listAt(layout, path);
    return (
      <ol className="flex flex-col gap-2" aria-label={column ? t("column") : t(`regions.${region}`)}>
        {list.map((block, i) => (
          <li
            key={block.id}
            draggable
            onDragStart={(e) => {
              e.stopPropagation();
              setDrag({ path, index: i });
            }}
            onDragOver={(e) => {
              if (drag?.path === path) e.preventDefault();
            }}
            onDrop={onDrop(path, i)}
            onDragEnd={() => setDrag(null)}
            className={`rounded-lg border bg-surface ${selected === block.id ? "border-primary" : "border-border"} ${drag?.path === path && drag.index === i ? "opacity-50" : ""}`}
          >
            <div className="flex items-center gap-2 px-3 py-2">
              <span className="cursor-grab select-none text-muted" aria-hidden="true">
                ⋮⋮
              </span>
              <button
                type="button"
                onClick={() => setSelected(selected === block.id ? null : block.id)}
                className="min-w-0 flex-1 truncate text-left text-sm text-foreground"
                aria-expanded={selected === block.id}
              >
                <span className="font-medium">{label(block.type)}</span>
                {summary(block) && <span className="ml-2 text-muted">{summary(block)}</span>}
              </button>
              <IconButton label={t("moveUp")} disabled={i === 0} onClick={() => update(withList(layout, path, move(list, i, i - 1)))}>
                ↑
              </IconButton>
              <IconButton label={t("moveDown")} disabled={i === list.length - 1} onClick={() => update(withList(layout, path, move(list, i, i + 1)))}>
                ↓
              </IconButton>
              <IconButton
                label={t("duplicate")}
                disabled={cannotAdd(layout, block.type, region, column ? list : undefined, page) !== null}
                onClick={() => {
                  const copy = cloneBlock(layout, block);
                  update(withList(layout, path, [...list.slice(0, i + 1), copy, ...list.slice(i + 1)]));
                }}
              >
                ⧉
              </IconButton>
              <IconButton
                label={t("remove")}
                onClick={() => {
                  update(replaceBlock(layout, block.id, null));
                  if (selected === block.id) setSelected(null);
                }}
              >
                ✕
              </IconButton>
            </div>
            {selected === block.id && (
              <div className="border-t border-border px-3 py-3">
                <BlockOptions
                  owner={owner}
                  block={block}
                  onChange={(next) => update(replaceBlock(layout, block.id, next))}
                />
                {block.type === "columns" && (
                  <div className={`mt-3 grid gap-3 ${block.columns?.length === 3 ? "md:grid-cols-3" : "md:grid-cols-2"}`}>
                    {(block.columns ?? []).map((_, n) => (
                      <div key={n} className="flex flex-col gap-2 rounded-lg border border-dashed border-border p-2">
                        <span className="font-mono text-[11px] uppercase tracking-[.08em] text-muted">
                          {t("columnN", { n: n + 1 })}
                        </span>
                        {renderList(`col:${block.id}:${n}`, "main", true)}
                        <AddBlock owner={owner} page={page} layout={layout} path={`col:${block.id}:${n}`} region="main" onAdd={update} onSelect={setSelected} />
                      </div>
                    ))}
                  </div>
                )}
              </div>
            )}
          </li>
        ))}
      </ol>
    );
  };

  return (
    <div className="flex flex-col gap-4">
      {notice}
      <div className="flex flex-wrap items-center gap-2">
        <span className="mr-auto text-sm text-muted">
          {saved ? t("customInUse") : t("defaultInUse")} · {t("blocksCount", { count: allBlocks(layout).length })}
        </span>
        {page !== "newsletter" && (
          <a href={viewHref} target="_blank" rel="noopener" className="text-sm text-primary no-underline hover:underline">
            {t("viewPage")}
          </a>
        )}
        <Button variant="secondary" onClick={reset} disabled={busy}>
          {saved ? t("reset") : tc("cancel")}
        </Button>
        <Button onClick={save} disabled={busy || !dirty}>
          {busy ? t("saving") : t("save")}
        </Button>
      </div>
      {error && <Alert kind="error">{error}</Alert>}
      <p className="text-[13px] text-muted">{t("help")}</p>
      <div className="grid gap-6 xl:grid-cols-[minmax(0,1fr)_280px]">
        <div className={`grid gap-6 ${page === "newsletter" ? "" : "md:grid-cols-[minmax(0,1.6fr)_minmax(0,1fr)]"}`}>
          {(page === "newsletter" ? (["main"] as const) : (["main", "aside"] as const)).map((region) => (
            <section key={region} className="flex min-w-0 flex-col gap-3">
              <h3 className="text-sm font-semibold text-foreground">{t(`regions.${region}`)}</h3>
              {renderList(region, region)}
              {region === "aside" && layout.aside.length === 0 && <p className="text-[13px] text-muted">{t("asideEmpty")}</p>}
              <AddBlock owner={owner} page={page} layout={layout} path={region} region={region} onAdd={update} onSelect={setSelected} />
            </section>
          ))}
        </div>
        <Wireframe layout={layout} selected={selected} onSelect={setSelected} label={label} title={t("wireframe")} />
      </div>
      <LivePreview
        page={page}
        layout={layout}
        preview={(l) => backend.preview(page, l)}
        href={(token) => href(page, token, sample)}
        sample={page === "tag" || page === "category" ? { value: sample, set: setSample } : undefined}
      />
    </div>
  );
}

/** How long the preview waits after the last edit before asking for a new draft. */
const PREVIEW_DELAY_MS = 1200;

/** Live preview: while open, every edit stores a new draft (after a short pause) and the page is
 * shown in a frame with it; for the newsletter the email (HTML and text) comes back directly. */
function LivePreview({
  page,
  layout,
  preview,
  href,
  sample,
}: {
  page: LayoutPage;
  layout: PageLayout;
  preview: (layout: PageLayout) => Promise<LayoutPreview>;
  href: (token: string) => string;
  sample?: { value: string; set: (v: string) => void };
}) {
  const t = useTranslations("Layouts");
  const [open, setOpen] = useState(false);
  const [result, setResult] = useState<LayoutPreview | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);
  const [showText, setShowText] = useState(false);
  const seq = useRef(0);

  useEffect(() => {
    if (!open) return;
    const n = ++seq.current;
    const timer = window.setTimeout(
      () => {
        setLoading(true);
        preview(layout)
          .then((res) => {
            if (n !== seq.current) return;
            setResult(res);
            setError(null);
          })
          .catch((err) => {
            if (n === seq.current) setError(errorText(err, t("previewError")));
          })
          .finally(() => {
            if (n === seq.current) setLoading(false);
          });
      },
      result ? PREVIEW_DELAY_MS : 0,
    );
    return () => window.clearTimeout(timer);
    // `result` only decides the first delay: not a trigger
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open, layout, preview, t]);

  return (
    <section className="flex flex-col gap-3" aria-label={t("preview")}>
      <div className="flex flex-wrap items-center gap-3">
        <Button variant="secondary" size="sm" onClick={() => setOpen(!open)} aria-expanded={open}>
          {open ? t("previewClose") : t("previewOpen")}
        </Button>
        {open && sample && (
          <FieldGroup>
            <Label htmlFor={`preview-sample-${page}`}>{t(page === "tag" ? "previewSampleTag" : "previewSampleCategory")}</Label>
            <Input id={`preview-sample-${page}`} value={sample.value} maxLength={80} onChange={(e) => sample.set(e.target.value.trim())} />
          </FieldGroup>
        )}
        {open && page === "newsletter" && result?.text && (
          <label className="flex items-center gap-2 text-sm text-foreground">
            <input type="checkbox" checked={showText} onChange={(e) => setShowText(e.target.checked)} />
            {t("previewText")}
          </label>
        )}
        {open && loading && <span className="text-[13px] text-muted">{t("previewUpdating")}</span>}
        {open && result && !loading && page !== "newsletter" && (
          <a href={href(result.token)} target="_blank" rel="noopener" className="text-sm text-primary no-underline hover:underline">
            {t("previewNewTab")}
          </a>
        )}
      </div>
      {open && error && <Alert kind="error">{error}</Alert>}
      {open && result && (
        <p className="text-[13px] text-muted">{t("previewNote", { minutes: Math.round(result.expires_in / 60) })}</p>
      )}
      {open &&
        result &&
        (page === "newsletter" ? (
          showText ? (
            <pre className="max-h-[640px] overflow-auto whitespace-pre-wrap rounded-lg border border-border bg-surface p-4 text-[13px] text-foreground">
              {result.text}
            </pre>
          ) : (
            <iframe
              title={t("preview")}
              sandbox=""
              srcDoc={`<!DOCTYPE html><html><body style="font-family:sans-serif;max-width:600px;margin:0 auto;color:#111;line-height:1.5;">${result.html ?? ""}</body></html>`}
              className="h-[640px] w-full rounded-lg border border-border bg-white"
            />
          )
        ) : (
          <iframe title={t("preview")} src={href(result.token)} className="h-[720px] w-full rounded-lg border border-border bg-background" />
        ))}
    </section>
  );
}

function IconButton({ label, children, ...props }: { label: string; children: ReactNode; disabled?: boolean; onClick: () => void }) {
  return (
    <button
      type="button"
      aria-label={label}
      title={label}
      className="grid h-7 w-7 place-items-center rounded text-sm text-muted hover:bg-foreground/5 hover:text-foreground disabled:opacity-30"
      {...props}
    >
      {children}
    </button>
  );
}

/** Short description of a block in the list: its title, text start or main option. */
function summary(block: LayoutBlock): string {
  if (block.title) return block.title;
  if (block.type === "text") return (block.markdown ?? "").replace(/\s+/g, " ").slice(0, 60);
  if (block.type === "button") return block.label ?? "";
  if (block.type === "image") return block.alt || block.url || "";
  if (block.type === "columns") return `${block.columns?.length ?? 2} ×`;
  return "";
}

function AddBlock({
  owner,
  page,
  layout,
  path,
  region,
  onAdd,
  onSelect,
}: {
  owner: LayoutOwner;
  page: LayoutPage;
  layout: PageLayout;
  path: ListPath;
  region: "main" | "aside";
  onAdd: (l: PageLayout) => void;
  onSelect: (id: string) => void;
}) {
  const t = useTranslations("Layouts");
  const column = path !== "main" && path !== "aside";
  const types = typesFor(owner, column ? "column" : region, page);
  const [type, setType] = useState(types[0]?.type ?? "text");
  const list = listAt(layout, path);
  const why = cannotAdd(layout, type, region, column ? list : undefined, page);
  return (
    <div className="flex items-center gap-2">
      <select className={selectClass} value={type} onChange={(e) => setType(e.target.value)} aria-label={t("blockType")}>
        {types.map((b) => (
          <option key={b.type} value={b.type}>
            {t(`types.${b.type}.name`)}
          </option>
        ))}
      </select>
      <Button
        variant="secondary"
        size="sm"
        disabled={why !== null}
        title={why ? t(`limits.${why}`) : t(`types.${type}.help`)}
        onClick={() => {
          const block = newBlock(layout, type);
          onAdd(withList(layout, path, [...list, block]));
          onSelect(block.id);
        }}
      >
        {t("add")}
      </Button>
    </div>
  );
}

/** Options form of one block. */
function BlockOptions({ owner, block, onChange }: { owner: LayoutOwner; block: LayoutBlock; onChange: (b: LayoutBlock) => void }) {
  const t = useTranslations("Layouts");
  const id = (k: string) => `${block.id}-${k}`;
  const set = (patch: Partial<LayoutBlock>) => {
    const next: LayoutBlock = { ...block, ...patch };
    for (const [k, v] of Object.entries(patch)) if (v === "" && k !== "markdown") delete (next as unknown as Record<string, unknown>)[k];
    onChange(next);
  };
  const text = (key: "title" | "tag" | "category" | "locale" | "url" | "alt" | "caption" | "link" | "label", max: number) => (
    <FieldGroup>
      <Label htmlFor={id(key)}>{t(`fields.${key}`)}</Label>
      <Input id={id(key)} value={block[key] ?? ""} maxLength={max} onChange={(e) => set({ [key]: e.target.value })} />
    </FieldGroup>
  );
  const limit = (max: number) => (
    <FieldGroup>
      <Label htmlFor={id("limit")}>{t("fields.limit")}</Label>
      <Input
        id={id("limit")}
        type="number"
        min={1}
        max={max}
        value={block.limit ?? ""}
        onChange={(e) => set({ limit: Math.max(1, Math.min(max, Number(e.target.value) || 1)) })}
      />
    </FieldGroup>
  );
  const help = <p className="text-[13px] text-muted">{t(`types.${block.type}.help`)}</p>;

  switch (block.type) {
    case "text":
      return (
        <div className="flex flex-col gap-3">
          {help}
          {text("title", 120)}
          <FieldGroup>
            <Label htmlFor={id("markdown")}>{t("fields.markdown")}</Label>
            <TextArea
              id={id("markdown")}
              value={block.markdown ?? ""}
              maxLength={20000}
              rows={8}
              aria-describedby={id("markdown-help")}
              onChange={(e) => set({ markdown: e.target.value })}
            />
            <FieldHelp id={id("markdown-help")}>{t("markdownHelp")}</FieldHelp>
          </FieldGroup>
        </div>
      );
    case "posts": {
      const views = owner === "space" ? SPACE_VIEWS : PLATFORM_VIEWS;
      return (
        <div className="flex flex-col gap-3">
          {help}
          {text("title", 120)}
          <FieldGroup>
            <Label htmlFor={id("view")}>{t("fields.view")}</Label>
            <select id={id("view")} className={selectClass} value={block.view ?? "list"} onChange={(e) => set({ view: e.target.value })}>
              {views.map((v) => (
                <option key={v} value={v}>
                  {t(`views.${v}`)}
                </option>
              ))}
            </select>
          </FieldGroup>
          {limit(50)}
          {text("tag", 50)}
          {text("category", 80)}
          {owner === "platform" && text("locale", 2)}
          <label className="flex items-center gap-2 text-sm text-foreground">
            <input type="checkbox" checked={block.filterable === true} onChange={(e) => set({ filterable: e.target.checked })} />
            {t("fields.filterable")}
          </label>
        </div>
      );
    }
    case "image":
      return (
        <div className="flex flex-col gap-3">
          {help}
          {text("url", 2000)}
          {text("alt", 300)}
          {text("caption", 300)}
          {text("link", 2000)}
        </div>
      );
    case "button":
      return (
        <div className="flex flex-col gap-3">
          {help}
          {text("label", 80)}
          {text("url", 2000)}
          <FieldGroup>
            <Label htmlFor={id("style")}>{t("fields.style")}</Label>
            <select
              id={id("style")}
              className={selectClass}
              value={block.style ?? "primary"}
              onChange={(e) => set({ style: e.target.value as "primary" | "secondary" })}
            >
              <option value="primary">{t("styles.primary")}</option>
              <option value="secondary">{t("styles.secondary")}</option>
            </select>
          </FieldGroup>
        </div>
      );
    case "index":
      return (
        <div className="flex flex-col gap-3">
          {help}
          {text("title", 120)}
        </div>
      );
    case "identity":
      return (
        <div className="flex flex-col gap-3">
          {help}
          <label className="flex items-center gap-2 text-sm text-foreground">
            <input type="checkbox" checked={block.cover !== false} onChange={(e) => set({ cover: e.target.checked })} />
            {t("fields.cover")}
          </label>
        </div>
      );
    case "trending":
      return (
        <div className="flex flex-col gap-3">
          {help}
          {limit(20)}
        </div>
      );
    case "blogs":
      return (
        <div className="flex flex-col gap-3">
          {help}
          {limit(24)}
        </div>
      );
    case "feed":
      return (
        <div className="flex flex-col gap-3">
          {help}
          {limit(50)}
        </div>
      );
    case "columns":
      return (
        <div className="flex flex-col gap-3">
          {help}
          <FieldGroup>
            <Label htmlFor={id("count")}>{t("fields.columns")}</Label>
            <select
              id={id("count")}
              className={selectClass}
              value={block.columns?.length ?? 2}
              onChange={(e) => onChange(resizeColumns(block, Number(e.target.value) === 3 ? 3 : 2))}
            >
              <option value={2}>2</option>
              <option value={3}>3</option>
            </select>
          </FieldGroup>
        </div>
      );
    default:
      return help;
  }
}

/** Schematic page: one box per block, in the two columns. Clicking a box selects the block. */
function Wireframe({
  layout,
  selected,
  onSelect,
  label,
  title,
}: {
  layout: PageLayout;
  selected: string | null;
  onSelect: (id: string) => void;
  label: (type: string) => string;
  title: string;
}) {
  const box = (b: LayoutBlock): ReactNode => (
    <button
      key={b.id}
      type="button"
      onClick={() => onSelect(b.id)}
      className={`flex w-full min-w-0 flex-col gap-1 rounded border px-1.5 py-1 text-left text-[10px] leading-tight ${selected === b.id ? "border-primary bg-primary/10 text-foreground" : "border-border bg-background text-muted"}`}
    >
      <span className="truncate">{b.title || label(b.type)}</span>
      {b.columns && (
        <span className={`grid gap-1 ${b.columns.length === 3 ? "grid-cols-3" : "grid-cols-2"}`}>
          {b.columns.map((col, i) => (
            <span key={i} className="flex min-h-4 flex-col gap-1 rounded border border-dashed border-border p-0.5">
              {col.map(box)}
            </span>
          ))}
        </span>
      )}
    </button>
  );
  return (
    <aside className="flex flex-col gap-2" aria-label={title}>
      <span className="font-mono text-[11px] uppercase tracking-[.08em] text-muted">{title}</span>
      <div className="rounded-lg border border-border bg-surface p-2">
        <div className="mb-2 h-3 rounded bg-foreground/10" aria-hidden="true" />
        <div className={`grid gap-2 ${layout.aside.length > 0 ? "grid-cols-[minmax(0,2fr)_minmax(0,1fr)]" : ""}`}>
          <div className="flex min-w-0 flex-col gap-1.5">{layout.main.map(box)}</div>
          {layout.aside.length > 0 && <div className="flex min-w-0 flex-col gap-1.5">{layout.aside.map(box)}</div>}
        </div>
      </div>
    </aside>
  );
}
