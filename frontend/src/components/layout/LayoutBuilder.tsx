"use client";

import { useTranslations } from "next-intl";
import { useCallback, useEffect, useMemo, useState, type DragEvent, type ReactNode } from "react";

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
  replaceBlock,
  resizeColumns,
  typesFor,
  withList,
  type ListPath,
} from "@/lib/layout";
import type { LayoutBlock, LayoutOwner, LayoutResponse, PageLayout } from "@/lib/types";

/** Calls of the builder, bound to a Space or to the platform. */
export interface LayoutBackend {
  get: () => Promise<LayoutResponse>;
  save: (layout: PageLayout) => Promise<LayoutResponse>;
  reset: () => Promise<void>;
}

const selectClass =
  "w-full rounded-lg border border-border bg-surface px-3 py-2.5 text-sm text-foreground focus:outline-none focus:border-primary focus:ring-[3px] focus:ring-primary/20";

function errorText(err: unknown, fallback: string): string {
  return err instanceof ApiClientError ? err.message : fallback;
}

/** Visual builder of a home page: blocks in a main and a side column, ordered by drag and drop or
 * with the arrow buttons, options per block, a wireframe of the page. Saving replaces the default
 * page; "Ripristina" goes back to it. */
export function LayoutBuilder({ owner, backend, viewHref, notice }: { owner: LayoutOwner; backend: LayoutBackend; viewHref: string; notice?: ReactNode }) {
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

  const load = useCallback(() => {
    backend
      .get()
      .then((res) => {
        setSaved(res.layout);
        setLayout(res.layout);
      })
      .catch((err) => {
        const unavailable = err instanceof ApiClientError && err.status === 404;
        setLoadError(unavailable ? t("unavailable") : errorText(err, t("loadError")));
      })
      .finally(() => setLoading(false));
  }, [backend, t]);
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
    const problem = checkLayout(layout);
    if (problem) {
      setError(t(`errors.${problem.key}`));
      if (problem.block) setSelected(problem.block);
      return;
    }
    setBusy(true);
    setError(null);
    try {
      const res = await backend.save(layout);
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
      await backend.reset();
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
            <Button onClick={() => update(defaultLayout(owner))}>{t("startFromDefault")}</Button>
            <Button variant="secondary" onClick={() => update({ main: [newBlock({ main: [], aside: [] }, "text")], aside: [] })}>
              {t("startEmpty")}
            </Button>
            <a href={viewHref} target="_blank" rel="noopener" className="self-center text-sm text-primary no-underline hover:underline">
              {t("viewPage")}
            </a>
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
                disabled={cannotAdd(layout, block.type, region, column ? list : undefined) !== null}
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
                        <AddBlock owner={owner} layout={layout} path={`col:${block.id}:${n}`} region="main" onAdd={update} onSelect={setSelected} />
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
        <a href={viewHref} target="_blank" rel="noopener" className="text-sm text-primary no-underline hover:underline">
          {t("viewPage")}
        </a>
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
        <div className="grid gap-6 md:grid-cols-[minmax(0,1.6fr)_minmax(0,1fr)]">
          {(["main", "aside"] as const).map((region) => (
            <section key={region} className="flex min-w-0 flex-col gap-3">
              <h3 className="text-sm font-semibold text-foreground">{t(`regions.${region}`)}</h3>
              {renderList(region, region)}
              {region === "aside" && layout.aside.length === 0 && <p className="text-[13px] text-muted">{t("asideEmpty")}</p>}
              <AddBlock owner={owner} layout={layout} path={region} region={region} onAdd={update} onSelect={setSelected} />
            </section>
          ))}
        </div>
        <Wireframe layout={layout} selected={selected} onSelect={setSelected} label={label} title={t("wireframe")} />
      </div>
    </div>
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
  layout,
  path,
  region,
  onAdd,
  onSelect,
}: {
  owner: LayoutOwner;
  layout: PageLayout;
  path: ListPath;
  region: "main" | "aside";
  onAdd: (l: PageLayout) => void;
  onSelect: (id: string) => void;
}) {
  const t = useTranslations("Layouts");
  const column = path !== "main" && path !== "aside";
  const types = typesFor(owner, column ? "column" : region);
  const [type, setType] = useState(types[0]?.type ?? "text");
  const list = listAt(layout, path);
  const why = cannotAdd(layout, type, region, column ? list : undefined);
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
