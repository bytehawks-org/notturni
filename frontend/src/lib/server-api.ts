import "server-only";

import { headers } from "next/headers";

import { AccessRequiredError, isAccessRequired } from "./access-required";
import { REVALIDATE_SECONDS, revalidateTags } from "./revalidate";
import { isSolo } from "./site";
import type {
  Backlink,
  BibliographyEntry,
  Blog,
  BlogConfig,
  Category,
  Interest,
  GraphData,
  InstanceConfig,
  LegalLink,
  LinkBibliographyEntry,
  MediaBibliographyEntry,
  OutlineNode,
  Page,
  Post,
  PostTranslationSummary,
  Profile,
  Publication,
  PublicationDetail,
  PublicBlog,
  PublicComment,
  PublicUser,
  SeoSite,
  SitemapPage,
  SpaceSitemap,
  TrendingTag,
} from "./types";

// Le pagine renderizzate lato server (Server Component) girano nel processo
// Node.js del container: a differenza del browser, non raggiungono il
// backend sulla porta pubblicata ma per nome servizio nella rete di compose
// (vedi NOCT_BACKEND_INTERNAL_URL in compose.yaml). NEXT_PUBLIC_API_URL resta
// per il codice lato client (lib/api.ts) — i due URL non sono la stessa cosa.
const BACKEND_INTERNAL_URL =
  process.env.NOCT_BACKEND_INTERNAL_URL || process.env.NEXT_PUBLIC_API_URL || "http://localhost:8000";

/** Per i contenuti di un blog `members` il backend risponde 401 `access_required` a una richiesta anonima. Con
 * `gate` le pagine che sanno mostrare un `AccessGate` ricevono `AccessRequiredError`; senza, il contenuto vale come
 * "non trovato" (404), com'era prima: feed, sitemap, ricerca, bibliografie e le altre pagine restano 404. */
export interface GateOption {
  gate?: boolean;
}

/** `true` se `res` è un 401 `access_required` e il chiamante vuole `null`; con `gate` lancia l'errore. */
async function accessRequiredAsNull(res: Response, gate: boolean | undefined): Promise<boolean> {
  if (!(await isAccessRequired(res))) return false;
  if (gate) throw new AccessRequiredError("login");
  return true;
}

/** Recupera un post pubblico dal suo permalink /{blogSlug}/{postSlug}.
 * Ritorna null se non trovato/non pubblicamente visibile (404 dal backend);
 * con `gate` lancia `AccessRequiredError` se il blog è
 * `members` (401 `access_required`); senza, `null` — qualsiasi altro errore viene propagato. */
export async function getPublicPostByPermalink(
  blogSlug: string,
  postSlug: string,
  { gate }: GateOption = {}
): Promise<Post | null> {
  const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/blogs/${blogSlug}/posts/${postSlug}`, {
    // Cacheato con finestra a tempo + tag: il backend invalida `post:…` e
    // `blog:…` al publish/update (vedi lib/revalidate.ts). Senza il webhook,
    // il post torna coerente comunque entro REVALIDATE_SECONDS.
    next: {
      revalidate: REVALIDATE_SECONDS,
      tags: [
        revalidateTags.post(blogSlug, postSlug),
        revalidateTags.blog(blogSlug),
        revalidateTags.feed(),
      ],
    },
  });
  if (await accessRequiredAsNull(res, gate)) return null;
  if (res.status === 404) return null;
  if (!res.ok) throw new Error(`Errore ${res.status} nel recupero del post.`);
  return (await res.json()) as Post;
}

/** Pagina statica pubblica di un blog, dal permalink /{blogSlug}/pagina/{pageSlug}
 * (CLAUDE.md #1, feature opt-in — vedi Blog.static_pages_enabled). `null` se
 * non trovata/non pubblicata (404). */
export async function getPublicPage(
  blogSlug: string,
  pageSlug: string,
  locale: string
): Promise<Page | null> {
  const res = await fetch(
    `${BACKEND_INTERNAL_URL}/api/v1/blogs/${blogSlug}/pages/${pageSlug}?locale=${locale}`,
    {
      next: {
        revalidate: REVALIDATE_SECONDS,
        tags: [revalidateTags.blogPage(blogSlug, pageSlug), revalidateTags.blog(blogSlug)],
      },
    }
  );
  if (res.status === 404) return null;
  if (!res.ok) throw new Error(`Errore ${res.status} nel recupero della pagina.`);
  return (await res.json()) as Page;
}

/** Pagina statica pubblica del sito principale, permalink dedicato
 * /p/{slug} (non legata a un blog — vedi backend/API.md). `null` se non
 * trovata/non pubblicata (404). */
export async function getPublicPlatformPage(slug: string, locale: string): Promise<Page | null> {
  const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/pages/${slug}?locale=${locale}`, {
    next: {
      revalidate: REVALIDATE_SECONDS,
      tags: [revalidateTags.platformPage(slug), revalidateTags.platformPages()],
    },
  });
  if (res.status === 404) return null;
  if (!res.ok) throw new Error(`Errore ${res.status} nel recupero della pagina.`);
  return (await res.json()) as Page;
}

/** Tutte le pagine statiche pubblicate del sito principale, lingua di
 * default — usato da `app/sitemap.ts`. Il routing i18n non è ancora
 * costruito lato frontend (CLAUDE.md #1), da cui la lingua fissa. */
export async function getPublicPlatformPages(): Promise<Page[]> {
  const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/pages?locale=it`, {
    next: { revalidate: REVALIDATE_SECONDS, tags: [revalidateTags.platformPages()] },
  });
  if (!res.ok) throw new Error(`Errore ${res.status} nel recupero delle pagine di piattaforma.`);
  return (await res.json()) as Page[];
}

const PRIMARY_SLUG_REVALIDATE_SECONDS = 5;

/** Slug del blog primario dell'istanza solo (`primary_blog_slug` di `GET /api/v1/config`). `null` in platform,
 * se non impostato, o se la richiesta fallisce (il sito resta utilizzabile senza). */
export async function getPrimaryBlogSlug(): Promise<string | null> {
  if (!isSolo()) return null;
  try {
    // Short window: before the first registration the slug is null, and a long cache would keep the
    // platform-style home for minutes after the owner registers.
    const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/config`, {
      next: { revalidate: PRIMARY_SLUG_REVALIDATE_SECONDS },
    });
    if (!res.ok) return null;
    const config = (await res.json()) as Partial<InstanceConfig>;
    return config.primary_blog_slug ?? null;
  } catch {
    return null;
  }
}

/** Dettaglio pubblico di un blog. `null` se non trovato o non visibile (404). Con `gate` lancia `AccessRequiredError` se il
 * blog esiste ma richiede il login (`members`, 401 `access_required`); senza, `null`. */
export async function getPublicBlog(slug: string, { gate }: GateOption = {}): Promise<Blog | null> {
  const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/blogs/${slug}`, {
    next: { revalidate: REVALIDATE_SECONDS, tags: [revalidateTags.blog(slug)] },
  });
  if (await accessRequiredAsNull(res, gate)) return null;
  if (res.status === 404) return null;
  if (!res.ok) throw new Error(`Errore ${res.status} nel recupero del blog.`);
  return (await res.json()) as Blog;
}

/** Post pubblicati di un blog, dal più recente — per la sua homepage pubblica (`/{blogSlug}`). Nessun header di
 * sessione: la richiesta è sempre anonima, quindi cacheabile. Per un blog `members` il backend risponde 401
 * `access_required` e con `gate` la funzione lancia `AccessRequiredError`: la pagina mostra un `AccessGate` che carica il contenuto
 * dal browser con il JWT in memoria. `private` resta 404. */
export async function getPublicBlogPosts(slug: string, { gate }: GateOption = {}): Promise<Post[] | null> {
  const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/blogs/${slug}/posts`, {
    next: { revalidate: REVALIDATE_SECONDS, tags: [revalidateTags.blog(slug)] },
  });
  if (await accessRequiredAsNull(res, gate)) return null;
  if (res.status === 404) return null;
  if (!res.ok) throw new Error(`Errore ${res.status} nel recupero dei post del blog.`);
  return (await res.json()) as Post[];
}

/** Bibliografia automatica del blog: tutte le note dei post pubblicati. */
export async function getBlogBibliography(slug: string): Promise<BibliographyEntry[] | null> {
  const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/blogs/${slug}/bibliography`, {
    next: { revalidate: REVALIDATE_SECONDS, tags: [revalidateTags.blog(slug)] },
  });
  if (res.status === 404) return null;
  if (!res.ok) throw new Error(`Errore ${res.status} nel recupero della bibliografia.`);
  return (await res.json()) as BibliographyEntry[];
}

/** CLAUDE.md #4: come sopra, per i media (immagini) citati nei post pubblicati. */
export async function getBlogMediaBibliography(slug: string): Promise<MediaBibliographyEntry[] | null> {
  const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/blogs/${slug}/media-bibliography`, {
    next: { revalidate: REVALIDATE_SECONDS, tags: [revalidateTags.blog(slug)] },
  });
  if (res.status === 404) return null;
  if (!res.ok) throw new Error(`Errore ${res.status} nel recupero della bibliografia dei media.`);
  return (await res.json()) as MediaBibliographyEntry[];
}

/** CLAUDE.md #4: come sopra, per i link citati nei post pubblicati. */
export async function getBlogLinksBibliography(slug: string): Promise<LinkBibliographyEntry[] | null> {
  const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/blogs/${slug}/links-bibliography`, {
    next: { revalidate: REVALIDATE_SECONDS, tags: [revalidateTags.blog(slug)] },
  });
  if (res.status === 404) return null;
  if (!res.ok) throw new Error(`Errore ${res.status} nel recupero della bibliografia dei link.`);
  return (await res.json()) as LinkBibliographyEntry[];
}

/** Feed multi-blog per la homepage: post pubblicati di tutti i blog, dal più recente. */
export async function getPublicFeed(
  options: { locale?: string; tag?: string; category?: string; limit?: number; offset?: number } = {}
): Promise<Post[]> {
  const params = new URLSearchParams();
  if (options.locale) params.set("locale", options.locale);
  if (options.tag) params.set("tag", options.tag);
  if (options.category) params.set("category", options.category);
  if (options.limit) params.set("limit", String(options.limit));
  if (options.offset) params.set("offset", String(options.offset));
  const qs = params.toString();
  const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/feed/posts${qs ? `?${qs}` : ""}`, {
    next: { revalidate: REVALIDATE_SECONDS, tags: [revalidateTags.feed()] },
  });
  if (!res.ok) throw new Error(`Errore ${res.status} nel recupero del feed.`);
  return (await res.json()) as Post[];
}

/** Directory pubblica dei blog indicizzabili (`GET /api/v1/blogs`, mockup
 * 4a/4c): ricerca `q`, filtro `locale`, ordinamento `active|new|followers`,
 * con i conteggi di post e follower. Tag `feed` (cambia con post, follow e blog):
 * si affida alla finestra a tempo `REVALIDATE_SECONDS`. */
export async function getPublicBlogs(
  options: { limit?: number; offset?: number; q?: string; locale?: string; sort?: "active" | "new" | "followers" } = {}
): Promise<PublicBlog[]> {
  const params = new URLSearchParams();
  if (options.limit) params.set("limit", String(options.limit));
  if (options.offset) params.set("offset", String(options.offset));
  if (options.q) params.set("q", options.q);
  if (options.locale) params.set("locale", options.locale);
  if (options.sort) params.set("sort", options.sort);
  const qs = params.toString();
  const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/blogs${qs ? `?${qs}` : ""}`, {
    next: { revalidate: REVALIDATE_SECONDS, tags: [revalidateTags.feed()] },
  });
  if (!res.ok) throw new Error(`Errore ${res.status} nel recupero della directory dei blog.`);
  return (await res.json()) as PublicBlog[];
}

/** Elenco pubblico degli interessi correnti (blocco "interessi utente",
 * `GET /api/v1/interests`) — usato dalle pagine server (directory utenti,
 * profilo pubblico) per risolvere le chiavi canoniche in etichette. */
export async function getPublicInterests(): Promise<Interest[]> {
  const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/interests`, {
    next: { revalidate: REVALIDATE_SECONDS },
  });
  if (!res.ok) return [];
  return (await res.json()) as Interest[];
}

/** La API ha risposto 429 a una ricerca: le pagine lo distinguono dagli altri errori. */
export class SearchRateLimitedError extends Error {
  constructor() {
    super("Errore 429 nella ricerca.");
    this.name = "SearchRateLimitedError";
  }
}

/** Fetch di ricerca: inoltra `x-forwarded-for` così com'è, senza aggiungere valori, perché la API
 * limiti le richieste per visitatore e non per processo del frontend (vedi NOCT_TRUSTED_PROXIES).
 * L'header è affidabile solo se il reverse proxy davanti al frontend lo riscrive. Contiene un IP
 * (dato personale): non va loggato. */
async function fetchSearch(url: string): Promise<Response> {
  const forwardedFor = (await headers()).get("x-forwarded-for");
  const res = await fetch(url, {
    cache: "no-store",
    headers: forwardedFor ? { "x-forwarded-for": forwardedFor } : {},
  });
  if (res.status === 429) throw new SearchRateLimitedError();
  return res;
}

/** Ricerca globale (`GET /api/v1/search/posts`): titolo/contenuto tra i post
 * pubblicati di ogni blog pubblico. Nessuna cache: `q` varia ad ogni
 * richiesta, cacheare per query non avrebbe beneficio (`cache: "no-store"`,
 * come i fetch autenticati/interattivi già presenti altrove). */
export async function searchPosts(
  q: string,
  options: { limit?: number; offset?: number } = {}
): Promise<Post[]> {
  const params = new URLSearchParams({ q });
  if (options.limit) params.set("limit", String(options.limit));
  if (options.offset) params.set("offset", String(options.offset));
  const res = await fetchSearch(`${BACKEND_INTERNAL_URL}/api/v1/search/posts?${params.toString()}`);
  if (!res.ok) throw new Error(`Errore ${res.status} nella ricerca.`);
  return (await res.json()) as Post[];
}

/** Ricerca ristretta a un singolo blog (`GET /api/v1/blogs/{slug}/search`) —
 * usata dalla pagina di ricerca sul sottodominio del blog. */
export async function searchBlogPosts(
  slug: string,
  q: string,
  options: { limit?: number; offset?: number } = {}
): Promise<Post[] | null> {
  const params = new URLSearchParams({ q });
  if (options.limit) params.set("limit", String(options.limit));
  if (options.offset) params.set("offset", String(options.offset));
  const res = await fetchSearch(`${BACKEND_INTERNAL_URL}/api/v1/blogs/${slug}/search?${params.toString()}`);
  if (res.status === 404) return null;
  if (!res.ok) throw new Error(`Errore ${res.status} nella ricerca.`);
  return (await res.json()) as Post[];
}

/** Lingue con almeno un post pubblico, con conteggio — per le pillole di
 * lingua della homepage (fino a 5, dalla più frequente: vedi
 * modules/discovery). */
export async function getFeedLocales(): Promise<{ locale: string; count: number }[]> {
  const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/feed/locales`, {
    next: { revalidate: REVALIDATE_SECONDS, tags: [revalidateTags.feed()] },
  });
  if (!res.ok) throw new Error(`Errore ${res.status} nel recupero delle lingue del feed.`);
  return (await res.json()) as { locale: string; count: number }[];
}

/** Tag più usati tra i post pubblicati di recente, per la sezione "di tendenza" della homepage. */
export async function getTrendingTags(
  options: { days?: number; limit?: number } = {}
): Promise<TrendingTag[]> {
  const params = new URLSearchParams();
  if (options.days) params.set("days", String(options.days));
  if (options.limit) params.set("limit", String(options.limit));
  const qs = params.toString();
  const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/feed/trending${qs ? `?${qs}` : ""}`, {
    next: { revalidate: REVALIDATE_SECONDS, tags: [revalidateTags.feed()] },
  });
  if (!res.ok) throw new Error(`Errore ${res.status} nel recupero delle tendenze.`);
  return (await res.json()) as TrendingTag[];
}

export interface CrawlDirectives {
  search_disallow: string[];
  ai_disallow: string[];
  ai_user_agents: string[];
}

/** Percorsi da escludere in robots.txt (`app/robots.ts`), calcolati dal
 * backend a partire dagli opt-in per crawler di
 * blog/post — vedi Blog.search_indexing_enabled/ai_crawling_enabled. */
export async function getCrawlDirectives(): Promise<CrawlDirectives> {
  const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/seo/crawl-directives`, {
    next: { revalidate: REVALIDATE_SECONDS, tags: [revalidateTags.feed()] },
  });
  if (!res.ok) throw new Error(`Errore ${res.status} nel recupero delle direttive crawler.`);
  return (await res.json()) as CrawlDirectives;
}

export interface SitemapEntries {
  blogs: { slug: string; updated_at: string }[];
  posts: { permalink: string; updated_at: string }[];
}

/** Voci per `sitemap.xml` (`app/sitemap.ts`): solo blog/post effettivamente
 * indicizzabili — stesso criterio di `getCrawlDirectives` sopra (vedi
 * crates/noct-posts/src/seo.rs). */
export async function getSitemapEntries(): Promise<SitemapEntries> {
  const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/seo/sitemap-entries`, {
    next: { revalidate: REVALIDATE_SECONDS, tags: [revalidateTags.feed()] },
  });
  if (!res.ok) throw new Error(`Errore ${res.status} nel recupero delle voci della sitemap.`);
  return (await res.json()) as SitemapEntries;
}

/** Traduzioni (famiglia `translation_group_id`) di un post pubblico — per i
 * link "Italiano · English" nella colonna laterale del post (mockup 1a). */
export async function getPublicPostTranslations(postId: string): Promise<PostTranslationSummary[]> {
  const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/posts/${postId}/translations`, {
    next: { revalidate: REVALIDATE_SECONDS, tags: [revalidateTags.feed()] },
  });
  if (!res.ok) throw new Error(`Errore ${res.status} nel recupero delle traduzioni del post.`);
  return (await res.json()) as PostTranslationSummary[];
}

/** Indice (albero) di uno Spazio wiki/docs nella lingua `locale`: solo le pagine pubblicate. */
export async function getPublicOutline(blogSlug: string, locale?: string): Promise<OutlineNode[]> {
  const query = locale ? `?locale=${encodeURIComponent(locale)}` : "";
  const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/blogs/${blogSlug}/outline${query}`, {
    next: { revalidate: REVALIDATE_SECONDS, tags: [revalidateTags.blog(blogSlug)] },
  });
  if (!res.ok) throw new Error(`Errore ${res.status} nel recupero dell'indice dello spazio.`);
  return (await res.json()) as OutlineNode[];
}

/** Pagine dello stesso Spazio che rimandano al post con un `[[link]]` (Spazi wiki/docs). */
export async function getPublicBacklinks(postId: string): Promise<Backlink[]> {
  const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/posts/${postId}/backlinks`, {
    next: { revalidate: REVALIDATE_SECONDS, tags: [revalidateTags.feed()] },
  });
  if (!res.ok) throw new Error(`Errore ${res.status} nel recupero dei backlink del post.`);
  return (await res.json()) as Backlink[];
}

/** Palette/tipografia del blog (`GET /blogs/{slug}/config`, pubblico per i
 * blog pubblici) — applicata alla root delle pagine del blog (mockup 3f). */
export async function getPublicBlogConfig(slug: string): Promise<BlogConfig | null> {
  const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/blogs/${slug}/config`, {
    next: { revalidate: REVALIDATE_SECONDS, tags: [revalidateTags.blog(slug)] },
  });
  if (!res.ok) return null;
  return (await res.json()) as BlogConfig;
}

/** Mappa dei collegamenti pubblica di un blog (`GET /blogs/{slug}/graph`). `null` se il proprietario non l'ha
 * abilitata o il blog non è visibile (il backend risponde 404): la pagina `/{slug}/mappa` non esiste in quel caso. */
export async function getPublicBlogGraph(slug: string): Promise<GraphData | null> {
  const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/blogs/${encodeURIComponent(slug)}/graph?limit=800`, {
    next: { revalidate: REVALIDATE_SECONDS, tags: [revalidateTags.blog(slug)] },
  });
  if (!res.ok) return null;
  return (await res.json()) as GraphData;
}

/** Directory pubblica degli utenti (`GET /api/v1/users`): ricerca `q`
 * (username/nome pubblico/bio), filtro `locale` (lingua madre), ordinamento
 * `new|followers` — stesso schema di `getPublicBlogs`. Esclude già lato
 * backend gli account inattivi/anonimizzati e chi ha scelto l'opt-out
 * (`User.directory_listed`). */
export async function getPublicUsers(
  options: {
    limit?: number;
    offset?: number;
    q?: string;
    locale?: string;
    interest?: string;
    sort?: "new" | "followers";
  } = {}
): Promise<PublicUser[]> {
  const params = new URLSearchParams();
  if (options.limit) params.set("limit", String(options.limit));
  if (options.offset) params.set("offset", String(options.offset));
  if (options.q) params.set("q", options.q);
  if (options.locale) params.set("locale", options.locale);
  if (options.interest) params.set("interest", options.interest);
  if (options.sort) params.set("sort", options.sort);
  const qs = params.toString();
  const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/users${qs ? `?${qs}` : ""}`, {
    next: { revalidate: REVALIDATE_SECONDS, tags: [revalidateTags.feed()] },
  });
  if (!res.ok) throw new Error(`Errore ${res.status} nel recupero della directory degli utenti.`);
  return (await res.json()) as PublicUser[];
}

/** Profilo pubblico (mockup 3e, `GET /users/{username}`, nessuna autenticazione
 * richiesta lato backend): renderizza sia i `<meta>` (layout.tsx) sia il
 * contenuto della pagina `/u/{username}` stessa. Tag `user:{username}`:
 * il backend lo invalida a modifica di profilo, avatar, link social, dominio
 * personale, follow e commenti dell'utente. */
export async function getPublicUserProfile(username: string): Promise<Profile | null> {
  const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/users/${username}`, {
    next: { revalidate: REVALIDATE_SECONDS, tags: [revalidateTags.user(username)] },
  });
  if (res.status === 404) return null;
  if (!res.ok) throw new Error(`Errore ${res.status} nel recupero del profilo.`);
  return (await res.json()) as Profile;
}

/** Post/blog/commenti pubblici firmati con lo username, e follower — usati
 * dalla tab del profilo pubblico `/u/{username}` (mockup 3e). Come
 * `getPublicUserProfile`: nessuna autenticazione richiesta; i post e i blog
 * portano anche il tag `feed`, perché cambiano a ogni modifica dei post. */
export async function getPublicUserPosts(username: string): Promise<Post[]> {
  const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/users/${username}/posts`, {
    next: { revalidate: REVALIDATE_SECONDS, tags: [revalidateTags.user(username), revalidateTags.feed()] },
  });
  if (!res.ok) return [];
  return (await res.json()) as Post[];
}

export async function getPublicUserBlogs(username: string): Promise<Blog[]> {
  const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/users/${username}/blogs`, {
    next: { revalidate: REVALIDATE_SECONDS, tags: [revalidateTags.user(username), revalidateTags.feed()] },
  });
  if (!res.ok) return [];
  return (await res.json()) as Blog[];
}

export async function getPublicUserComments(username: string): Promise<PublicComment[]> {
  const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/users/${username}/comments`, {
    next: { revalidate: REVALIDATE_SECONDS, tags: [revalidateTags.user(username)] },
  });
  if (!res.ok) return [];
  return (await res.json()) as PublicComment[];
}

export async function getPublicUserFollowers(username: string): Promise<string[]> {
  const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/users/${username}/followers`, {
    next: { revalidate: REVALIDATE_SECONDS, tags: [revalidateTags.user(username)] },
  });
  if (!res.ok) return [];
  const rows = (await res.json()) as { username: string }[];
  return rows.map((r) => r.username);
}

export interface PlatformFooter {
  column1: string | null;
  column2: string | null;
  column3: string | null;
  bottom_bar: string | null;
}

/** Footer di piattaforma (Markdown grezzo, non ancora renderizzato), mostrato
 * su ogni pagina pubblica di piattaforma e di ogni blog. Pubblico, un solo
 * tag di invalidazione condiviso (non per-blog). */
export async function getPlatformFooter(): Promise<PlatformFooter> {
  const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/footer`, {
    next: { revalidate: REVALIDATE_SECONDS, tags: [revalidateTags.platformFooter()] },
  });
  if (!res.ok) return { column1: null, column2: null, column3: null, bottom_bar: null };
  return (await res.json()) as PlatformFooter;
}

/** Documenti legali pubblicati (privacy, cookie) nella lingua richiesta o nella migliore disponibile: link del
 * footer. In caso di errore nessun link, mai un errore di pagina. */
export async function getPublicLegalLinks(locale: string): Promise<LegalLink[]> {
  try {
    const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/legal/public?locale=${encodeURIComponent(locale)}`, {
      next: { revalidate: REVALIDATE_SECONDS, tags: [revalidateTags.platformPages()] },
    });
    return res.ok ? ((await res.json()) as LegalLink[]) : [];
  } catch {
    return [];
  }
}

/** Una pagina del sito nella prima lingua disponibile tra quelle indicate, poi tra le sue traduzioni pubblicate.
 * Restituisce anche l'elenco delle lingue in cui esiste, per il selettore. */
export async function getPublicPlatformPageForLocales(
  slug: string,
  preferred: string[]
): Promise<{ page: Page; locales: string[] } | null> {
  const tried = new Set<string>();
  let found: Page | null = null;
  for (const locale of preferred.filter(Boolean)) {
    if (tried.has(locale)) continue;
    tried.add(locale);
    found = await getPublicPlatformPage(slug, locale);
    if (found) break;
  }
  if (!found) return null;
  let locales = [found.locale];
  try {
    const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/pages/${found.id}/translations`, {
      next: { revalidate: REVALIDATE_SECONDS, tags: [revalidateTags.platformPage(slug), revalidateTags.platformPages()] },
    });
    if (res.ok) locales = ((await res.json()) as { locale: string }[]).map((t) => t.locale);
  } catch {
    // il selettore delle lingue è un di più
  }
  return { page: found, locales };
}

/** Identità e meta tag del portale (modulo `branding`). `null` se il modulo è spento o il backend non risponde: il
 * layout usa i valori predefiniti, mai un errore di pagina. */
export async function getSiteSeo(locale: string): Promise<SeoSite | null> {
  try {
    const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/seo/site?locale=${encodeURIComponent(locale)}`, {
      next: { revalidate: REVALIDATE_SECONDS, tags: [revalidateTags.siteSeo()] },
    });
    return res.ok ? ((await res.json()) as SeoSite) : null;
  } catch {
    return null;
  }
}

/** Una pagina della sitemap globale (`GET /seo/sitemap`). */
export async function getSitemapPage(offset: number, limit: number): Promise<SitemapPage | null> {
  try {
    const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/seo/sitemap?offset=${offset}&limit=${limit}`, {
      next: { revalidate: REVALIDATE_SECONDS, tags: [revalidateTags.feed(), revalidateTags.siteSeo(), revalidateTags.platformPages()] },
    });
    return res.ok ? ((await res.json()) as SitemapPage) : null;
  } catch {
    return null;
  }
}

/** Sitemap di uno Spazio; `null` se non esiste o non è indicizzabile. Senza cache: con una cache a tempo Next
 * continua a servire l'ultimo 200 quando il backend passa a 404 (Spazio non più indicizzabile). */
export async function getSpaceSitemap(slug: string): Promise<SpaceSitemap | null> {
  try {
    const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/blogs/${encodeURIComponent(slug)}/sitemap`, {
      cache: "no-store",
    });
    return res.ok ? ((await res.json()) as SpaceSitemap) : null;
  } catch {
    return null;
  }
}

/** Categorie del blog per i filtri della sua home pubblica (mockup 3f). */
export async function getPublicBlogCategories(slug: string): Promise<Category[]> {
  const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/blogs/${slug}/categories`, {
    next: { revalidate: REVALIDATE_SECONDS, tags: [revalidateTags.blog(slug)] },
  });
  if (!res.ok) return [];
  return (await res.json()) as Category[];
}

/** B9: pubblicazioni pubbliche del blog (solo con capitoli pubblicati). */
export async function getPublicPublications(slug: string): Promise<Publication[]> {
  const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/blogs/${slug}/publications`, {
    next: { revalidate: REVALIDATE_SECONDS, tags: [revalidateTags.blog(slug)] },
  });
  if (!res.ok) return [];
  return (await res.json()) as Publication[];
}

/** B9: indice dei capitoli di una pubblicazione; `null` se non esiste o non ha capitoli pubblicati. */
export async function getPublicPublication(slug: string, name: string): Promise<PublicationDetail | null> {
  const res = await fetch(`${BACKEND_INTERNAL_URL}/api/v1/blogs/${slug}/publications/${name}`, {
    next: { revalidate: REVALIDATE_SECONDS, tags: [revalidateTags.blog(slug)] },
  });
  if (res.status === 404) return null;
  if (!res.ok) throw new Error(`Errore ${res.status} nel recupero della pubblicazione.`);
  return (await res.json()) as PublicationDetail;
}
