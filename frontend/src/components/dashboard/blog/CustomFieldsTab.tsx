"use client";

import { useTranslations } from "next-intl";
import { useCallback, useEffect, useState, type FormEvent } from "react";

import { Alert } from "@/components/ui/Alert";
import { Button } from "@/components/ui/Button";
import { Card, CardTitle } from "@/components/ui/Card";
import { Toggle } from "@/components/ui/Controls";
import { FieldGroup, FieldHelp, Input, Label, TextArea } from "@/components/ui/Field";
import { SkeletonRows } from "@/components/ui/States";
import { useToast } from "@/components/ui/Toast";
import { ApiClientError, api } from "@/lib/api";
import { useAuth } from "@/lib/auth-context";
import type { CustomField, CustomFieldType } from "@/lib/types";

import { errorMessage } from "./shared";

export const CUSTOM_FIELD_TYPES: CustomFieldType[] = ["text", "textarea", "number", "date", "url", "boolean", "select"];
const MAX_FIELDS = 30;

/** Key suggested from the label: lowercase ASCII letters, digits and `_`, starting with a letter. */
export function suggestKey(label: string): string {
  const base = label
    .normalize("NFD")
    .replace(/[̀-ͯ]/g, "")
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "_")
    .replace(/^[^a-z]+/, "")
    .replace(/_+$/, "");
  return base.slice(0, 40);
}

interface Draft {
  label: string;
  key: string;
  keyTouched: boolean;
  fieldType: CustomFieldType;
  options: string;
  help: string;
  public: boolean;
}

const EMPTY: Draft = { label: "", key: "", keyTouched: false, fieldType: "text", options: "", help: "", public: true };

const splitOptions = (raw: string) =>
  raw
    .split("\n")
    .map((o) => o.trim())
    .filter(Boolean);

/** Custom fields of the Space (owner only, module `custom_fields`): definition, order, visibility.
 * The writers fill them in the post editor. */
export function CustomFieldsTab({ blogSlug }: { blogSlug: string }) {
  const { authFetch } = useAuth();
  const t = useTranslations("CustomFieldsTab");
  const tc = useTranslations("Common");
  const notify = useToast();

  const [fields, setFields] = useState<CustomField[] | null>(null);
  const [unavailable, setUnavailable] = useState(false);
  const [draft, setDraft] = useState<Draft>(EMPTY);
  // field being edited (key and type cannot change)
  const [editing, setEditing] = useState<CustomField | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const load = useCallback(() => {
    authFetch((token) => api.customFields.list(token, blogSlug))
      .then(setFields)
      .catch((err) => {
        if (err instanceof ApiClientError && err.status === 404) setUnavailable(true);
        else setError(errorMessage(err, tc("unexpectedError")));
      });
  }, [authFetch, blogSlug, tc]);
  useEffect(load, [load]);

  function edit(field: CustomField) {
    setEditing(field);
    setError(null);
    setDraft({
      label: field.label,
      key: field.key,
      keyTouched: true,
      fieldType: field.field_type,
      options: field.options.join("\n"),
      help: field.help,
      public: field.public,
    });
  }

  function reset() {
    setEditing(null);
    setDraft(EMPTY);
  }

  async function submit(event: FormEvent) {
    event.preventDefault();
    setBusy(true);
    setError(null);
    const options = draft.fieldType === "select" ? splitOptions(draft.options) : undefined;
    try {
      if (editing) {
        const updated = await authFetch((token) =>
          api.customFields.update(token, blogSlug, editing.id, {
            label: draft.label,
            help: draft.help,
            public: draft.public,
            ...(options ? { options } : {}),
          })
        );
        setFields((list) => (list ?? []).map((f) => (f.id === updated.id ? updated : f)));
        notify(t("saved"));
      } else {
        const created = await authFetch((token) =>
          api.customFields.create(token, blogSlug, {
            key: draft.key,
            label: draft.label,
            field_type: draft.fieldType,
            help: draft.help,
            public: draft.public,
            ...(options ? { options } : {}),
          })
        );
        setFields((list) => [...(list ?? []), created]);
        notify(t("created"));
      }
      reset();
    } catch (err) {
      setError(errorMessage(err, tc("unexpectedError")));
    } finally {
      setBusy(false);
    }
  }

  async function remove(field: CustomField) {
    if (!window.confirm(t("confirmDelete", { label: field.label }))) return;
    setError(null);
    try {
      await authFetch((token) => api.customFields.remove(token, blogSlug, field.id));
      setFields((list) => (list ?? []).filter((f) => f.id !== field.id));
      if (editing?.id === field.id) reset();
    } catch (err) {
      setError(errorMessage(err, tc("unexpectedError")));
    }
  }

  /** Swaps the position of a field with its neighbour, then renumbers the list from 0. */
  async function move(index: number, delta: -1 | 1) {
    if (!fields) return;
    const target = index + delta;
    if (target < 0 || target >= fields.length) return;
    const next = [...fields];
    [next[index], next[target]] = [next[target], next[index]];
    setFields(next);
    try {
      await Promise.all(
        next.map((f, position) =>
          f.position === position
            ? Promise.resolve(f)
            : authFetch((token) => api.customFields.update(token, blogSlug, f.id, { position }))
        )
      ).then((list) => setFields(list));
    } catch (err) {
      setError(errorMessage(err, tc("unexpectedError")));
      load();
    }
  }

  if (unavailable) return <Alert kind="info">{t("unavailable")}</Alert>;
  if (!fields) return error ? <Alert kind="error">{error}</Alert> : <SkeletonRows rows={4} />;

  const selectClass =
    "w-full rounded-lg border border-border bg-surface px-3 py-2.5 text-sm text-foreground focus:outline-none focus:border-primary focus:ring-[3px] focus:ring-primary/20 disabled:opacity-60";
  const full = !editing && fields.length >= MAX_FIELDS;

  return (
    <div className="flex max-w-3xl flex-col gap-6">
      <p className="text-sm text-muted">{t("intro")}</p>

      <Card>
        <CardTitle>{t("listTitle")}</CardTitle>
        {fields.length === 0 ? (
          <p className="mt-3 text-sm text-muted">{t("empty")}</p>
        ) : (
          <ul className="mt-3 flex flex-col divide-y divide-border">
            {fields.map((f, i) => (
              <li key={f.id} className="flex flex-wrap items-center justify-between gap-3 py-3 text-sm">
                <div className="min-w-0">
                  <div className="font-medium text-foreground">
                    {f.label}{" "}
                    <span className="font-normal text-muted">
                      · {t(`types.${f.field_type}`)} · {f.public ? t("public") : t("private")}
                    </span>
                  </div>
                  <div className="mt-0.5 font-mono text-[12px] text-muted">{f.key}</div>
                </div>
                <div className="flex items-center gap-1">
                  <Button type="button" variant="ghost" size="sm" onClick={() => move(i, -1)} disabled={i === 0} aria-label={t("moveUp", { label: f.label })}>
                    ↑
                  </Button>
                  <Button
                    type="button"
                    variant="ghost"
                    size="sm"
                    onClick={() => move(i, 1)}
                    disabled={i === fields.length - 1}
                    aria-label={t("moveDown", { label: f.label })}
                  >
                    ↓
                  </Button>
                  <Button type="button" variant="secondary" size="sm" onClick={() => edit(f)}>
                    {t("edit")}
                  </Button>
                  <Button type="button" variant="danger" size="sm" onClick={() => remove(f)}>
                    {t("delete")}
                  </Button>
                </div>
              </li>
            ))}
          </ul>
        )}
      </Card>

      <Card>
        <CardTitle>{editing ? t("editTitle", { label: editing.label }) : t("newTitle")}</CardTitle>
        <form onSubmit={submit} className="mt-4 flex flex-col gap-4">
          <FieldGroup>
            <Label htmlFor="cf-label">{t("label")}</Label>
            <Input
              id="cf-label"
              value={draft.label}
              maxLength={80}
              required
              onChange={(e) => {
                const label = e.target.value;
                setDraft((d) => ({ ...d, label, key: d.keyTouched ? d.key : suggestKey(label) }));
              }}
            />
          </FieldGroup>
          <FieldGroup>
            <Label htmlFor="cf-key">{t("key")}</Label>
            <Input
              id="cf-key"
              value={draft.key}
              maxLength={40}
              required
              pattern="[a-z][a-z0-9_]*"
              disabled={!!editing}
              aria-describedby="cf-key-help"
              onChange={(e) => setDraft((d) => ({ ...d, key: e.target.value, keyTouched: true }))}
            />
            <FieldHelp id="cf-key-help">{t("keyHelp")}</FieldHelp>
          </FieldGroup>
          <FieldGroup>
            <Label htmlFor="cf-type">{t("type")}</Label>
            <select
              id="cf-type"
              value={draft.fieldType}
              disabled={!!editing}
              onChange={(e) => setDraft((d) => ({ ...d, fieldType: e.target.value as CustomFieldType }))}
              className={selectClass}
            >
              {CUSTOM_FIELD_TYPES.map((ty) => (
                <option key={ty} value={ty}>
                  {t(`types.${ty}`)}
                </option>
              ))}
            </select>
          </FieldGroup>
          {draft.fieldType === "select" && (
            <FieldGroup>
              <Label htmlFor="cf-options">{t("options")}</Label>
              <TextArea
                id="cf-options"
                rows={4}
                value={draft.options}
                aria-describedby="cf-options-help"
                onChange={(e) => setDraft((d) => ({ ...d, options: e.target.value }))}
              />
              <FieldHelp id="cf-options-help">{editing ? t("optionsEditHelp") : t("optionsHelp")}</FieldHelp>
            </FieldGroup>
          )}
          <FieldGroup>
            <Label htmlFor="cf-help">{t("help")}</Label>
            <Input id="cf-help" value={draft.help} maxLength={200} onChange={(e) => setDraft((d) => ({ ...d, help: e.target.value }))} />
          </FieldGroup>
          <Toggle checked={draft.public} onChange={(v) => setDraft((d) => ({ ...d, public: v }))} label={t("publicToggle")} />

          {error && <Alert kind="error">{error}</Alert>}
          {full && <p className="text-[13px] text-muted">{t("full", { max: MAX_FIELDS })}</p>}

          <div className="flex gap-2">
            <Button type="submit" disabled={busy || full}>
              {editing ? t("save") : t("add")}
            </Button>
            {editing && (
              <Button type="button" variant="secondary" onClick={reset}>
                {tc("cancel")}
              </Button>
            )}
          </div>
        </form>
      </Card>
    </div>
  );
}
