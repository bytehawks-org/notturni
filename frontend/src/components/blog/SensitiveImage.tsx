import { FillImage } from "@/components/FillImage";
import { ExpandIcon } from "@/components/editor/icons";

/**
 * Un'immagine di copertina (blog o post) pubblica, con lo stesso trucco CSS
 * label→checkbox delle immagini sensibili nel corpo del post (vedi
 * lib/markdown.ts::wrapSensitiveImages) e il relativo pulsante di
 * ingrandimento per la Lightbox (Rifinitura #1, components/Lightbox.tsx) —
 * mai un <div> al posto del <label> (il click non arriverebbe al checkbox).
 * Nessun JS qui: il click sul pulsante è intercettato dalla delega globale
 * di LightboxProvider via `.lightbox-expand-btn`/`data-lightbox-src`, quindi
 * questo resta un componente server-safe (usabile da Server Component).
 */
export function SensitiveImage({
  src,
  alt = "",
  sensitive,
  className,
  revealLabel,
  sensitiveLabel,
  expandLabel = "Ingrandisci",
  priority = false,
  sizes = "(min-width: 768px) 1184px, 100vw",
  objectPosition,
}: {
  src: string;
  alt?: string;
  sensitive: boolean;
  className: string;
  revealLabel: string;
  sensitiveLabel: string;
  expandLabel?: string;
  /** Copertina nella prima schermata (LCP): caricamento immediato e priorità alta. */
  priority?: boolean;
  /** Larghezza di rendering per il browser, che sceglie la variante dal `srcset`. */
  sizes?: string;
  /** Valore CSS `object-position` dell'immagine (es. punto focale della copertina). */
  objectPosition?: string;
}) {
  // Stile solo quando serve, così le immagini senza posizione restano invariate.
  const style = objectPosition ? { objectPosition } : undefined;
  if (!sensitive) {
    return (
      <div className={`relative ${className}`}>
        <FillImage
          src={src}
          // Con `alt` vuoto l'immagine sarebbe presentazionale e il conflitto
          // con `role="button"` violerebbe la regola axe `presentation-role-conflict`.
          // Il fallback `expandLabel` dà un nome accessibile al controllo da
          // tastiera, senza `aria-label` separato.
          alt={alt || expandLabel}
          data-lightbox="1"
          tabIndex={0}
          role="button"
          sizes={sizes}
          priority={priority}
          className="object-cover"
          style={style}
        />
      </div>
    );
  }
  return (
    <label className={`sensitive-image-wrapper ${className}`}>
      <input type="checkbox" className="sensitive-image-toggle" aria-label={revealLabel} />
      <FillImage src={src} alt={alt} sizes={sizes} priority={priority} className="object-cover" style={style} />
      <span className="sensitive-image-overlay">{sensitiveLabel}</span>
      <button type="button" className="lightbox-expand-btn" data-lightbox-src={src} data-lightbox-alt={alt} aria-label={expandLabel}>
        <ExpandIcon />
      </button>
    </label>
  );
}
