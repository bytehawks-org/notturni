"use client";

import { useTranslations } from "next-intl";
import { useCallback, useEffect, useState, type FormEvent } from "react";

import { Alert } from "@/components/ui/Alert";
import { Button } from "@/components/ui/Button";
import { Card, CardTitle } from "@/components/ui/Card";
import { FieldGroup, FieldHelp, Input, Label, TextArea } from "@/components/ui/Field";
import { SkeletonRows } from "@/components/ui/States";
import { useToast } from "@/components/ui/Toast";
import { ApiClientError } from "@/lib/api";
import type { SnippetCatalog, SnippetDef, SnippetInput, SnippetParam, SnippetPreviewInput, SnippetResult } from "@/lib/types";

/** Backend calls of one scope (Space or platform), already bound to the token and the Space. */
export interface SnippetBackend {
  list: () => Promise<SnippetCatalog>;
  create: (input: SnippetInput) => Promise<SnippetDef>;
  update: (id: string, input: Partial<Omit<SnippetInput, "name">>) => Promise<SnippetDef>;
  remove: (id: string) => Promise<void>;
  preview: (input: SnippetPreviewInput) => Promise<{ snippets: SnippetResult[] }>;
}

interface SnippetManagerProps {
  backend: SnippetBackend;
  /** Which saved snippets this user edits: the Space ones (owner) or the platform ones (administrators). */
  editable: "space" | "platform" | null;
}

const NAME_RE = /^[a-z][a-z0-9_-]{0,39}$/;

/** Example tag of a snippet: the required parameters with a placeholder value. */
export function exampleTag(def: Pick<SnippetDef, "name" | "params">): string {
  const required = def.params.filter((p) => p.required);
  if (required.length === 0) return `[[noct:${def.name}]]`;
  if (required.length === 1 && def.params[0]?.name === required[0].name) return `[[noct:${def.name}:${required[0].name}]]`;
  return `[[noct:${def.name}:${required.map((p) => `${p.name}=…`).join(",")}]]`;
}

interface Draft {
  name: string;
  description: string;
  params: SnippetParam[];
  html: string;
  text: string;
}

const EMPTY: Draft = { name: "", description: "", params: [], html: "", text: "" };
const EMPTY_PARAM: SnippetParam = { name: "", description: "", default: null, required: false };

function message(err: unknown, fallback: string): string {
  return err instanceof ApiClientError ? err.message : fallback;
}

/** Catalog of the snippets (base, platform, Space) with their syntax, and the editor of the
 * snippets of one scope with a live preview. Shared by the Space dashboard and the admin area. */
export function SnippetManager({ backend, editable }: SnippetManagerProps) {
  const t = useTranslations("Snippets");
  const tc = useTranslations("Common");
  const notify = useToast();
  const [catalog, setCatalog] = useState<SnippetCatalog | null>(null);
  const [unavailable, setUnavailable] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [draft, setDraft] = useState<Draft>(EMPTY);
  const [editing, setEditing] = useState<SnippetDef | null>(null);
  const [busy, setBusy] = useState(false);
  const [sample, setSample] = useState("");
  const [preview, setPreview] = useState<SnippetResult | null>(null);

  const load = useCallback(() => {
    backend
      .list()
      .then(setCatalog)
      .catch((err) => {
        if (err instanceof ApiClientError && err.status === 404) setUnavailable(true);
        else setError(message(err, tc("unexpectedError")));
      });
  }, [backend, tc]);
  useEffect(load, [load]);

  function edit(def: SnippetDef) {
    setEditing(def);
    setError(null);
    setPreview(null);
    setSample(exampleTag(def));
    setDraft({ name: def.name, description: def.description, params: def.params, html: def.template_html, text: def.template_text });
  }

  function reset() {
    setEditing(null);
    setDraft(EMPTY);
    setPreview(null);
    setSample("");
  }

  const setParam = (i: number, patch: Partial<SnippetParam>) =>
    setDraft((d) => ({ ...d, params: d.params.map((p, j) => (j === i ? { ...p, ...patch } : p)) }));

  const cleanParams = () =>
    draft.params
      .filter((p) => p.name.trim())
      .map((p) => ({ ...p, name: p.name.trim(), default: p.default?.trim() ? p.default.trim() : null }));

  async function submit(event: FormEvent) {
    event.preventDefault();
    setBusy(true);
    setError(null);
    const body = { description: draft.description, params: cleanParams(), template_html: draft.html, template_text: draft.text };
    try {
      if (editing) {
        await backend.update(editing.id, body);
        notify(t("saved"));
      } else {
        await backend.create({ name: draft.name, ...body });
        notify(t("created"));
      }
      reset();
      load();
    } catch (err) {
      setError(message(err, tc("unexpectedError")));
    } finally {
      setBusy(false);
    }
  }

  async function remove(def: SnippetDef) {
    if (!window.confirm(t("confirmDelete", { name: def.name }))) return;
    setError(null);
    try {
      await backend.remove(def.id);
      if (editing?.id === def.id) reset();
      load();
    } catch (err) {
      setError(message(err, tc("unexpectedError")));
    }
  }

  async function runPreview() {
    if (!NAME_RE.test(draft.name)) {
      setError(t("nameInvalid"));
      return;
    }
    setError(null);
    const content = sample.trim() || `[[noct:${draft.name}]]`;
    try {
      const res = await backend.preview({
        content,
        draft: { name: draft.name, params: cleanParams(), template_html: draft.html, template_text: draft.text },
      });
      setPreview(res.snippets[0] ?? null);
    } catch (err) {
      setError(message(err, tc("unexpectedError")));
    }
  }

  async function copy(tag: string) {
    try {
      await navigator.clipboard.writeText(tag);
      notify(t("copied", { tag }));
    } catch {
      /* clipboard not available: the tag stays visible */
    }
  }

  if (unavailable) return <Alert kind="info">{t("unavailable")}</Alert>;
  if (!catalog) return error ? <Alert kind="error">{error}</Alert> : <SkeletonRows rows={4} />;

  const groups: { key: "base" | "platform" | "space"; list: SnippetDef[] }[] = [
    { key: "base", list: catalog.base },
    { key: "platform", list: catalog.platform },
    ...(catalog.space ? [{ key: "space" as const, list: catalog.space }] : []),
  ];

  return (
    <div className="flex max-w-3xl flex-col gap-6">
      <div className="flex flex-col gap-2 text-sm text-muted">
        <p>{t("intro")}</p>
        <p className="font-mono text-[12px]">{t("syntax")}</p>
      </div>

      {groups.map(({ key, list }) => (
        <Card key={key}>
          <CardTitle>{t(`group.${key}`)}</CardTitle>
          {list.length === 0 ? (
            <p className="mt-3 text-sm text-muted">{t("empty")}</p>
          ) : (
            <ul className="mt-3 flex flex-col divide-y divide-border">
              {list.map((def) => (
                <li key={`${key}-${def.name}`} className="flex flex-wrap items-start justify-between gap-3 py-3 text-sm">
                  <div className="min-w-0 flex-1">
                    <div className="font-mono text-foreground">{exampleTag(def)}</div>
                    {def.description && <div className="mt-0.5 text-muted">{def.description}</div>}
                    {def.params.length > 0 && (
                      <ul className="mt-1 text-[12px] text-muted">
                        {def.params.map((p) => (
                          <li key={p.name}>
                            <span className="font-mono">{p.name}</span>
                            {p.required ? ` · ${t("required")}` : p.default ? ` · ${t("defaultValue", { value: p.default })}` : ""}
                            {p.description ? ` — ${p.description}` : ""}
                          </li>
                        ))}
                      </ul>
                    )}
                  </div>
                  <div className="flex items-center gap-1">
                    <Button type="button" variant="ghost" size="sm" onClick={() => copy(exampleTag(def))}>
                      {t("copy")}
                    </Button>
                    {editable === key && (
                      <>
                        <Button type="button" variant="secondary" size="sm" onClick={() => edit(def)}>
                          {t("edit")}
                        </Button>
                        <Button type="button" variant="danger" size="sm" onClick={() => remove(def)}>
                          {t("delete")}
                        </Button>
                      </>
                    )}
                  </div>
                </li>
              ))}
            </ul>
          )}
        </Card>
      ))}

      {editable && (
        <Card>
          <CardTitle>{editing ? t("editTitle", { name: editing.name }) : t("newTitle")}</CardTitle>
          <form onSubmit={submit} className="mt-4 flex flex-col gap-4">
            <FieldGroup>
              <Label htmlFor="sn-name">{t("name")}</Label>
              <Input
                id="sn-name"
                value={draft.name}
                maxLength={40}
                required
                pattern="[a-z][a-z0-9_\-]*"
                disabled={!!editing}
                aria-describedby="sn-name-help"
                onChange={(e) => setDraft((d) => ({ ...d, name: e.target.value }))}
              />
              <FieldHelp id="sn-name-help">{t("nameHelp")}</FieldHelp>
            </FieldGroup>
            <FieldGroup>
              <Label htmlFor="sn-desc">{t("description")}</Label>
              <Input id="sn-desc" value={draft.description} maxLength={300} onChange={(e) => setDraft((d) => ({ ...d, description: e.target.value }))} />
            </FieldGroup>

            <fieldset className="flex flex-col gap-2">
              <legend className="text-sm font-medium text-foreground">{t("params")}</legend>
              <p className="text-[12px] text-muted">{t("paramsHelp")}</p>
              {draft.params.map((p, i) => (
                <div key={i} className="flex flex-wrap items-center gap-2">
                  <Input aria-label={t("paramName")} placeholder={t("paramName")} value={p.name} maxLength={40} className="w-32 font-mono" onChange={(e) => setParam(i, { name: e.target.value })} />
                  <Input aria-label={t("paramDefault")} placeholder={t("paramDefault")} value={p.default ?? ""} maxLength={400} className="w-32" onChange={(e) => setParam(i, { default: e.target.value })} />
                  <Input aria-label={t("paramDescription")} placeholder={t("paramDescription")} value={p.description} maxLength={200} className="min-w-40 flex-1" onChange={(e) => setParam(i, { description: e.target.value })} />
                  <label className="flex items-center gap-1 text-[12px] text-muted">
                    <input type="checkbox" checked={p.required} onChange={(e) => setParam(i, { required: e.target.checked })} />
                    {t("required")}
                  </label>
                  <Button type="button" variant="ghost" size="sm" onClick={() => setDraft((d) => ({ ...d, params: d.params.filter((_, j) => j !== i) }))} aria-label={t("removeParam", { name: p.name || String(i + 1) })}>
                    ✕
                  </Button>
                </div>
              ))}
              {draft.params.length < 10 && (
                <div>
                  <Button type="button" variant="secondary" size="sm" onClick={() => setDraft((d) => ({ ...d, params: [...d.params, EMPTY_PARAM] }))}>
                    {t("addParam")}
                  </Button>
                </div>
              )}
            </fieldset>

            <FieldGroup>
              <Label htmlFor="sn-html">{t("templateHtml")}</Label>
              <TextArea id="sn-html" rows={8} required className="font-mono text-[13px]" value={draft.html} aria-describedby="sn-html-help" onChange={(e) => setDraft((d) => ({ ...d, html: e.target.value }))} />
              <FieldHelp id="sn-html-help">{t("templateHelp")}</FieldHelp>
            </FieldGroup>
            <FieldGroup>
              <Label htmlFor="sn-text">{t("templateText")}</Label>
              <TextArea id="sn-text" rows={4} className="font-mono text-[13px]" value={draft.text} aria-describedby="sn-text-help" onChange={(e) => setDraft((d) => ({ ...d, text: e.target.value }))} />
              <FieldHelp id="sn-text-help">{t("templateTextHelp")}</FieldHelp>
            </FieldGroup>

            <FieldGroup>
              <Label htmlFor="sn-sample">{t("sample")}</Label>
              <div className="flex gap-2">
                <Input id="sn-sample" className="flex-1 font-mono" value={sample} placeholder={draft.name ? `[[noct:${draft.name}]]` : ""} onChange={(e) => setSample(e.target.value)} />
                <Button type="button" variant="secondary" onClick={runPreview}>
                  {t("preview")}
                </Button>
              </div>
            </FieldGroup>
            {preview && (
              <div className="flex flex-col gap-2 rounded-lg border border-border p-3">
                {preview.error ? (
                  <Alert kind="error">{t(`errors.${preview.error}`)}</Alert>
                ) : (
                  <>
                    {/* HTML sanitized by the backend, shown in an isolated frame anyway */}
                    <iframe title={t("previewHtml")} sandbox="" srcDoc={preview.html} className="h-48 w-full rounded border border-border bg-white" />
                    <pre className="whitespace-pre-wrap text-[12px] text-muted">{preview.text}</pre>
                  </>
                )}
              </div>
            )}

            {error && <Alert kind="error">{error}</Alert>}
            <div className="flex gap-2">
              <Button type="submit" disabled={busy}>
                {editing ? t("save") : t("add")}
              </Button>
              {editing && (
                <Button type="button" variant="secondary" onClick={reset}>
                  {tc("cancel")}
                </Button>
              )}
            </div>
          </form>
          <p className="mt-3 text-[12px] text-muted">{t("guide")}</p>
        </Card>
      )}
    </div>
  );
}
