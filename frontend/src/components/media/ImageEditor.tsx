"use client";

import "react-image-crop/dist/ReactCrop.css";

import { useTranslations } from "next-intl";
import { useEffect, useId, useRef, useState } from "react";
import ReactCrop from "react-image-crop";

import { Alert } from "@/components/ui/Alert";
import { Button } from "@/components/ui/Button";
import { FilterChip } from "@/components/ui/Pill";
import { ApiClientError } from "@/lib/api";
import type { MediaCrop, MediaEditPayload } from "@/lib/types";

import { IDENTITY, type Transform, centeredCrop, editPayload, rotatedSize, turn } from "./image-edit-geometry";

const PRESETS = ["none", "free", "1:1", "4:3", "16:9", "21:9"] as const;
type Preset = (typeof PRESETS)[number];

/** Long side limit of the preview canvas, to bound memory use. The server edits the stored file. */
const PREVIEW_MAX = 1600;
/** A new crop area is a little smaller than the image, so its handles are visible. */
const INITIAL_SCALE = 0.9;

function aspectOf(preset: Preset): number | undefined {
  const [w, h] = preset.split(":").map(Number);
  return h ? w / h : undefined;
}

export interface ImageEditorProps {
  src: string;
  alt: string;
  /** Sends `use_as_cover`: the copy becomes the blog cover. */
  useAsCover?: boolean;
  /** Saves the copy. A rejection keeps the dialog open and shows the message. */
  onSave: (payload: MediaEditPayload) => Promise<unknown>;
  /** Called after a successful save and when the user cancels. */
  onClose: () => void;
}

/**
 * Modal editor: rotate, flip and crop, saved as a copy. The canvas is for display only: its pixels
 * are never read, because a storage image from another origin taints it.
 */
export function ImageEditor({ src, alt, useAsCover = false, onSave, onClose }: ImageEditorProps) {
  const t = useTranslations("ImageEditor");
  const tc = useTranslations("Common");
  const titleId = useId();
  const dialogRef = useRef<HTMLDialogElement>(null);
  const imageRef = useRef<HTMLImageElement>(null);
  const canvasRef = useRef<HTMLCanvasElement>(null);

  const [natural, setNatural] = useState<{ width: number; height: number } | null>(null);
  const [loadFailed, setLoadFailed] = useState(false);
  const [transform, setTransform] = useState<Transform>(IDENTITY);
  const [preset, setPreset] = useState<Preset>("none");
  const [crop, setCrop] = useState<MediaCrop | null>(null);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const shown = natural ? rotatedSize(natural.width, natural.height, transform.rotate) : null;
  const payload = editPayload(transform, crop, useAsCover);

  useEffect(() => {
    const dialog = dialogRef.current;
    if (!dialog) return;
    const trigger = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    const previousOverflow = document.body.style.overflow;
    dialog.showModal();
    document.body.style.overflow = "hidden";
    return () => {
      document.body.style.overflow = previousOverflow;
      if (dialog.open) dialog.close();
      trigger?.focus();
    };
  }, []);

  useEffect(() => {
    const canvas = canvasRef.current;
    const image = imageRef.current;
    if (!canvas || !image || !natural) return;
    const scale = Math.min(1, PREVIEW_MAX / Math.max(natural.width, natural.height));
    const width = Math.max(1, Math.round(natural.width * scale));
    const height = Math.max(1, Math.round(natural.height * scale));
    const size = rotatedSize(width, height, transform.rotate);
    canvas.width = size.width;
    canvas.height = size.height;
    const context = canvas.getContext("2d");
    if (!context) return;
    // Canvas transforms apply in reverse order: the image is rotated first, then flipped.
    context.translate(size.width / 2, size.height / 2);
    context.scale(transform.flipHorizontal ? -1 : 1, transform.flipVertical ? -1 : 1);
    context.rotate((transform.rotate * Math.PI) / 180);
    context.drawImage(image, -width / 2, -height / 2, width, height);
  }, [natural, transform]);

  /** Applies a rotation or flip. The crop area restarts, because it refers to the previous image. */
  function change(next: Transform) {
    setTransform(next);
    if (natural && preset !== "none") {
      const size = rotatedSize(natural.width, natural.height, next.rotate);
      setCrop(centeredCrop(size.width, size.height, aspectOf(preset), INITIAL_SCALE));
    } else {
      setCrop(null);
    }
  }

  function choose(next: Preset) {
    setPreset(next);
    setCrop(next === "none" || !shown ? null : centeredCrop(shown.width, shown.height, aspectOf(next), INITIAL_SCALE));
  }

  async function save() {
    if (!payload) return;
    setSaving(true);
    setError(null);
    try {
      await onSave(payload);
      onClose();
    } catch (err) {
      setError(err instanceof ApiClientError ? err.message : tc("unexpectedError"));
      setSaving(false);
    }
  }

  /** A save in progress cannot be cancelled. */
  function cancel() {
    if (!saving) onClose();
  }

  const disabled = !natural || saving;

  return (
    <dialog
      ref={dialogRef}
      aria-labelledby={titleId}
      onKeyDown={(e) => {
        if (e.key !== "Escape") return;
        e.preventDefault();
        cancel();
      }}
      onCancel={(e) => {
        e.preventDefault();
        cancel();
      }}
      // The browser can close the dialog on its own: keep the state of the caller in step.
      onClose={(e) => {
        if (!e.currentTarget.open) onClose();
      }}
      className="fixed inset-0 m-0 h-dvh max-h-none w-full max-w-none flex-col gap-3 overflow-y-auto bg-surface p-4 text-foreground backdrop:bg-[rgb(10_10_12/0.55)] open:flex sm:m-auto sm:h-fit sm:max-h-[92dvh] sm:max-w-3xl sm:rounded-xl sm:border sm:border-border sm:shadow-soft"
    >
      <div className="flex items-center justify-between gap-3">
        <h2 id={titleId} className="font-serif text-xl">
          {t("title")}
        </h2>
        <button type="button" onClick={cancel} disabled={saving} aria-label={tc("close")} className="h-11 w-11 shrink-0 rounded-full text-muted hover:text-foreground">
          ✕
        </button>
      </div>
      <p className="text-[13px] text-muted">{useAsCover ? t("coverNote") : t("copyNote")}</p>

      {/* Source of the canvas drawing; never shown. */}
      {/* eslint-disable-next-line @next/next/no-img-element -- external URL storage */}
      <img
        ref={imageRef}
        src={src}
        alt=""
        hidden
        data-testid="editor-source"
        onLoad={(e) => setNatural({ width: e.currentTarget.naturalWidth, height: e.currentTarget.naturalHeight })}
        onError={() => setLoadFailed(true)}
      />
      {loadFailed && <Alert kind="error">{t("loadError")}</Alert>}
      {!natural && !loadFailed && <p className="text-sm text-muted">{tc("loading")}</p>}
      <div className={natural ? "flex justify-center" : "hidden"}>
        <ReactCrop
          crop={crop ? { unit: "%", x: crop.x * 100, y: crop.y * 100, width: crop.width * 100, height: crop.height * 100 } : undefined}
          aspect={aspectOf(preset)}
          disabled={saving}
          keepSelection
          onChange={(_, area) => {
            if (preset === "none") setPreset("free");
            setCrop({ x: area.x / 100, y: area.y / 100, width: area.width / 100, height: area.height / 100 });
          }}
        >
          <canvas ref={canvasRef} role="img" aria-label={alt} className="block h-auto max-h-[50dvh] w-auto max-w-full" />
        </ReactCrop>
      </div>

      <div role="group" aria-label={t("transform")} className="flex flex-wrap gap-2">
        <Button type="button" variant="secondary" size="sm" className="min-h-11" disabled={disabled} onClick={() => change(turn(transform, "left"))}>
          {t("rotateLeft")}
        </Button>
        <Button type="button" variant="secondary" size="sm" className="min-h-11" disabled={disabled} onClick={() => change(turn(transform, "right"))}>
          {t("rotateRight")}
        </Button>
        <Button type="button" variant="secondary" size="sm" className="min-h-11" disabled={disabled} aria-pressed={transform.flipHorizontal} onClick={() => change({ ...transform, flipHorizontal: !transform.flipHorizontal })}>
          {t("flipHorizontal")}
        </Button>
        <Button type="button" variant="secondary" size="sm" className="min-h-11" disabled={disabled} aria-pressed={transform.flipVertical} onClick={() => change({ ...transform, flipVertical: !transform.flipVertical })}>
          {t("flipVertical")}
        </Button>
      </div>

      <fieldset disabled={disabled} className="flex flex-wrap gap-2 [&>button]:min-h-11 [&>button]:min-w-11">
        <legend className="mb-1.5 text-xs font-semibold uppercase tracking-[.04em] text-muted">{t("crop")}</legend>
        {PRESETS.map((p) => (
          <FilterChip key={p} active={preset === p} onClick={() => choose(p)}>
            {p === "none" || p === "free" ? t(p) : p}
          </FilterChip>
        ))}
      </fieldset>
      {crop && <p className="text-[13px] text-muted">{t("keyboardHelp")}</p>}

      {error && <Alert kind="error">{error}</Alert>}

      <div className="flex flex-wrap justify-end gap-2">
        <Button type="button" variant="ghost" className="min-h-11" disabled={saving} onClick={cancel}>
          {tc("cancel")}
        </Button>
        <Button type="button" className="min-h-11" disabled={disabled || !payload} onClick={() => void save()}>
          {saving ? t("saving") : t("save")}
        </Button>
      </div>
    </dialog>
  );
}
