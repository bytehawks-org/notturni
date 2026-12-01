import { useTranslations } from "next-intl";
import { useId } from "react";

/**
 * Upload option of identity images (avatar, favicon, share image). Unchecked by default:
 * the backend removes private metadata, such as the GPS position, from the file.
 */
export function KeepMetadataCheckbox({ checked, onChange, disabled = false }: { checked: boolean; onChange: (checked: boolean) => void; disabled?: boolean }) {
  const t = useTranslations("KeepMetadata");
  const helpId = useId();
  return (
    <div className="flex flex-col">
      <label className="flex min-h-11 items-center gap-1.5 text-[13px] text-muted">
        <input type="checkbox" checked={checked} onChange={(e) => onChange(e.target.checked)} disabled={disabled} aria-describedby={helpId} />
        {t("label")}
      </label>
      <p id={helpId} className="text-xs text-muted">
        {t("help")}
      </p>
    </div>
  );
}
