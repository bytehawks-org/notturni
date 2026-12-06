import { isSolo } from "@/lib/site";
import type { VerificationTier } from "@/lib/types";

/** Profile verification badge (Bluesky, Instagram, Twitter style), CLAUDE.md #5.
 * "bronze" comes from a custom domain verified through DNS. "gold", "silver" and "blue"
 * come from lists, including domain lists maintained by hand by a Super Admin
 * (/admin/impostazioni, Verification section; see the backend app/domain/verification.py).
 * "none" renders nothing. In solo mode (`NOCT_DEPLOYMENT_MODE=solo`) the badge is never shown.
 * This holds on both server and client (see `lib/site.ts`). */
const TIER_COLORS: Record<Exclude<VerificationTier, "none">, string> = {
  bronze: "#B08D57",
  silver: "#A8A9AD",
  gold: "#D4AF37",
  blue: "var(--primary, #2563eb)",
};

// Italian fallback, used if the caller does not pass `label`. The real callers
// (u/[username]/page.tsx, dashboard/profile/page.tsx) pass the localized entry
// VerificationTier.<tier> (next-intl) instead. Otherwise English users would always see the Italian label.
const DEFAULT_TIER_LABELS: Record<Exclude<VerificationTier, "none">, string> = {
  bronze: "Verificato — dominio personalizzato",
  silver: "Verificato — argento",
  gold: "Verificato — oro",
  blue: "Verificato — blu",
};

export function VerificationBadge({
  tier,
  size = 16,
  label,
}: {
  tier: VerificationTier;
  size?: number;
  label?: string;
}) {
  if (tier === "none" || isSolo()) return null;

  const color = TIER_COLORS[tier];
  const resolvedLabel = label ?? DEFAULT_TIER_LABELS[tier];

  return (
    <svg
      viewBox="0 0 24 24"
      width={size}
      height={size}
      fill={color}
      role="img"
      aria-label={resolvedLabel}
      className="inline-block shrink-0 align-middle"
    >
      <title>{resolvedLabel}</title>
      <path d="M12 1.5l2.6 1.6 3-.4 1 2.9 2.7 1.5-.7 3 1.9 2.4-1.9 2.4.7 3-2.7 1.5-1 2.9-3-.4L12 22.5l-2.6-1.6-3 .4-1-2.9-2.7-1.5.7-3-1.9-2.4 1.9-2.4-.7-3 2.7-1.5 1-2.9 3 .4L12 1.5Z" />
      <path
        d="M8.2 12.3l2.6 2.6 5-5"
        fill="none"
        stroke="var(--surface, #fff)"
        strokeWidth="1.8"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
    </svg>
  );
}
