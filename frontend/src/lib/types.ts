import type { SensitivityCategory } from "./content-media";
import type { CoverImageFormat } from "./cover-image";

export type PlatformRole = "super_admin" | "amministratore" | "moderatore" | "utente";
export type MfaMethod = "totp" | "email";

export interface CurrentUser {
  id: string;
  username: string;
  email: string;
  /** Alias pubblico globale scelto dall'utente — vedi Profile.display_name. */
  display_name: string | null;
  mfa_enabled: boolean;
  platform_role: PlatformRole;
  /** B6: lingua dell'interfaccia scelta (null = default di piattaforma). */
  ui_locale: string | null;
  /** Reader account (solo): may only use its own profile, comments and reports. */
  is_reader?: boolean;
}

/** cosa mostrare come nome autore sui propri post quando il
 * blog non impone un alias. */
export type PostAuthorNameStyle = "username" | "full_name" | "display_name" | "verified_domain";

export const POST_AUTHOR_NAME_STYLE_LABELS: Record<PostAuthorNameStyle, string> = {
  username: "Username",
  full_name: "Nome e cognome",
  display_name: "Alias del profilo",
  verified_domain: "Nome utente verificato",
};

export const PLATFORM_ADMIN_ROLES: PlatformRole[] = ["super_admin", "amministratore"];
/** Ruoli con accesso al pannello di moderazione commenti trasversale
 * (ROADMAP.md §1): gli admin di piattaforma più il ruolo Moderatore, che
 * non vede invece le altre sezioni di amministrazione. */
export const PLATFORM_MODERATION_ROLES: PlatformRole[] = ["super_admin", "amministratore", "moderatore"];

/** Il refresh token non è più qui: viaggia solo in un cookie httpOnly
 * impostato dal backend, mai leggibile da
 * JS/localStorage — ROADMAP.md "Sessione in localStorage". */
export interface SessionResponse {
  access_token: string;
  token_type: string;
}

export interface MfaRequiredResponse {
  mfa_required: true;
  method: MfaMethod;
  challenge: string;
}

export type LoginResponse = SessionResponse | MfaRequiredResponse;

export function isMfaRequired(res: LoginResponse): res is MfaRequiredResponse {
  return (res as MfaRequiredResponse).mfa_required === true;
}

/** public: tutti; members: solo utenti autenticati; private: diario del solo proprietario. */
export type BlogVisibility = "public" | "members" | "private";

/** Tipologia di Spazio: fissata alla creazione. */
export type SpaceKind = "blog" | "wiki" | "docs";

/** Struttura delle pagine pubbliche: feed cronologico, wiki (albero + backlink) o docs (sidebar + indice). */
export type SpaceDisplayMode = "feed" | "wiki" | "docs";

export const BLOG_VISIBILITY_LABELS: Record<BlogVisibility, string> = {
  public: "Pubblico",
  members: "Solo iscritti alla piattaforma",
  private: "Privato (diario)",
};

/** Ruolo utente specifico di un blog (CLAUDE.md #1). */
export type BlogRole = "autore" | "co_autore" | "revisore" | "mediatore";

/** Ruoli assegnabili invitando un collaboratore. */
export const INVITABLE_BLOG_ROLES: Extract<BlogRole, "co_autore" | "mediatore">[] = [
  "co_autore",
  "mediatore",
];

export const MAX_BLOG_SUBTITLE = 64;
export const MAX_BLOG_DESCRIPTION = 256;

/** Chi può commentare (CLAUDE.md #1): default di blog, con eventuale
 * override per singolo post (vedi Post.comments_mode/effective_comments_mode). */
export type CommentsMode = "everyone" | "members" | "closed";

export const COMMENTS_MODES: CommentsMode[] = ["everyone", "members", "closed"];

export interface Blog {
  id: string;
  slug: string;
  title: string;
  /** Sottotitolo breve (max 64 caratteri). */
  subtitle: string | null;
  /** Descrizione breve del blog (max 256 caratteri). */
  description: string | null;
  kind: SpaceKind;
  display_mode: SpaceDisplayMode;
  visibility: BlogVisibility;
  custom_domain: string | null;
  comments_mode: CommentsMode;
  /** @menzioni nel contenuto trasformate in link (default: true). */
  mentions_enabled: boolean;
  /** Pagine statiche del blog: feature opt-in, disattiva di default. */
  static_pages_enabled: boolean;
  /** Mappa dei collegamenti pubblica su `/{slug}/mappa` (opt-in, disattiva di default). */
  public_map_enabled: boolean;
  /** Opt-in per crawler, attivi di default.
   * Escludere il blog esclude anche tutti i suoi post, indipendentemente da
   * un eventuale override di Post.search_indexing_enabled/ai_crawling_enabled. */
  search_indexing_enabled: boolean;
  ai_crawling_enabled: boolean;
  /** Invio automatico di una notifica newsletter ad ogni post pubblicato
   *, gestito da PATCH .../newsletter/settings. */
  newsletter_auto_notify_enabled: boolean;
  /** Come sopra, gestiti dallo stesso endpoint: nome mittente e banner
   * mostrati nelle email di campagna (app/workers/newsletter_consumer.py). */
  newsletter_sender_name: string | null;
  newsletter_banner_url: string | null;
  newsletter_banner_alt_text: string;
  default_locale: string;
  /** Lingue secondarie del blog (informative), oltre a default_locale. */
  extra_locales: string[];
  /** B4: chiusura automatica dei commenti N giorni dopo la pubblicazione (null = mai). */
  comments_auto_close_days: number | null;
  /** Pausa volontaria del proprietario: i lettori vedono una pagina "in pausa". */
  is_paused: boolean;
  /** Sospensione da parte di un admin di piattaforma. */
  is_suspended: boolean;
  /** Cancellazione con tolleranza: ripristinabile finché il purge (30 giorni) non passa. */
  deleted_at: string | null;
  /** Nome pubblico predefinito per i testi scritti su questo blog — vedi Post.author_display_name. */
  default_author_display_name: string | null;
  /** Banner della home pubblica (facoltativo): stessa moderazione automatica
   * dei media di contenuto, avviso manuale indipendente dalle categorie. */
  cover_image_url: string | null;
  cover_image_is_sensitive: boolean;
  cover_image_categories: SensitivityCategory[];
  cover_image_alt_text: string;
  /** Formato della copertina (`panoramic|standard|tall`): proporzione sul sito pubblico. */
  cover_image_format: CoverImageFormat;
  /** Punto focale verticale della copertina, 0..100 (50 = centro). */
  cover_image_focus_y: number;
  /** Favicon dedicata del blog (facoltativa): nessuna moderazione, icona di identità. */
  favicon_url: string | null;
  /** `null` per chiunque non sia il proprietario stesso (CLAUDE.md #8): non
   * correla un blog che usa un alias con l'id dell'utente reale dietro. */
  owner_id: string | null;
  created_at: string;
}

/** Voce di `GET /blogs` (directory pubblica): blog più i conteggi delle card. */
export interface PublicBlog extends Blog {
  post_count: number;
  follower_count: number;
  last_published_at: string | null;
}

/** Voce di `GET /users` (directory pubblica utenti): sottoinsieme di
 * `Profile` per le card, più il conteggio follower — stesso schema di
 * `PublicBlog` per la directory blog. */
export interface PublicUser {
  username: string;
  display_name: string | null;
  bio: string | null;
  avatar_url: string | null;
  verification_tier: VerificationTier;
  custom_domain: string | null;
  interests: string[];
  follower_count: number;
}

/** `GET /blogs/{slug}/overview`: conteggi per la tab Panoramica. */
export interface BlogOverview {
  posts_total: number;
  posts_published: number;
  posts_scheduled: number;
  posts_draft: number;
  posts_in_review: number;
  followers: number;
  members: number;
  pending_comments: number;
  approved_comments: number;
  media: number;
  last_published_at: string | null;
  /** Letture aggregate per giorno UTC, ultimi 30 giorni (giorni vuoti a 0). */
  reads_30d: { day: string; reads: number }[];
  reads_total_30d: number;
  /** Byte su storage (media + backup); `null` se non calcolabile. */
  storage_bytes: number | null;
  /** Limite impostato da un Super Admin, in MB; `null` = nessun limite. */
  storage_limit_mb: number | null;
}

export interface MembershipBlog {
  blog: Blog;
  role: BlogRole;
  /** Alias con cui l'utente firma i post su questo specifico blog. */
  author_display_name: string | null;
}

export interface BlogMember {
  user_id: string;
  username: string;
  avatar_url: string | null;
  role: BlogRole;
  author_display_name: string | null;
  created_at: string;
}

export type BlogInvitationStatus = "pending" | "accepted" | "declined" | "revoked";

export interface BlogInvitation {
  id: string;
  blog_slug: string;
  blog_title: string;
  role: BlogRole;
  status: BlogInvitationStatus;
  invited_username: string;
  invited_by_username: string;
  created_at: string;
  responded_at: string | null;
}

export interface BlogConfig {
  palette?: Record<string, string>;
  /** Variante scura (stessi vincoli della palette), applicata in tema scuro sulle pagine pubbliche del blog. */
  palette_dark?: Record<string, string>;
  typography?: Record<string, string>;
  layout?: string;
  /** Override per questo blog delle sole colonne 1/2 del footer di
   * piattaforma (Markdown libero) — mai la colonna 3 né la barra inferiore,
   * sempre e solo di piattaforma. Assente/vuoto: eredita il default. */
  footer?: { column1?: string | null; column2?: string | null };
  [key: string]: unknown;
}

/** Stessi elenchi curati di `crates/noct-blogs/src/rules.rs` (CLAUDE.md
 * §5 Estetica: titoli in serif, corpo/link in sans-serif) — tenerli in
 * sincronia se cambia uno dei due lati. */
export const SERIF_FONTS = ["Lora", "Merriweather", "Playfair Display", "Source Serif 4", "Crimson Pro"];
export const SANS_SERIF_FONTS = ["Inter", "Nunito Sans", "Work Sans", "Source Sans 3", "Karla"];
/** Font monospace per i blocchi di codice (blocco "evidenziazione sintassi"):
 * stesso principio degli elenchi sopra, conta come terzo font verso il
 * limite di 3 di CLAUDE.md §5 Estetica insieme a titoli/corpo. */
export const MONOSPACE_FONTS = ["JetBrains Mono", "Fira Code", "IBM Plex Mono", "Source Code Pro", "Space Mono"];

/** Stati persistiti dal backend (app/models/post.py). "Pianificato" non è uno
 * stato a sé: è `published` con `published_at` nel futuro — vedi lib/post-status.ts. */
export type PostStatus = "draft" | "pending_review" | "published";

export interface Post {
  id: string;
  blog_id: string;
  author_id: string;
  author_display_name: string;
  /** Avatar dell'autore, se impostato — null anche se il nome mostrato è un alias. */
  author_avatar_url: string | null;
  locale: string;
  translation_group_id: string;
  title: string;
  slug: string;
  content: string;
  cover_image_url: string | null;
  /** Risultato della moderazione automatica al momento dell'upload — vedi API.md. */
  cover_image_is_sensitive: boolean;
  /** Categorie di avviso scelte manualmente dal modal stile Bluesky (CLAUDE.md #3). */
  cover_image_categories: SensitivityCategory[];
  /** Testo alternativo della cover (accessibilità), indipendente dall'eventuale
   * alt text della stessa immagine in libreria media. */
  cover_image_alt_text: string;
  /** Single post only. */
  image_metadata?: ImageMetadataMap;
  status: PostStatus;
  published_at: string | null;
  created_at: string;
  /** Permalink leggibile /{blog_slug}/{slug}, senza UUID. */
  blog_slug: string;
  permalink: string;
  /** Se il blog ha le @menzioni attive: il rendering le trasforma in link. */
  mentions_enabled: boolean;
  /** Note a piè di pagina, ordinate per `idx`. Assenti se il modulo `notes` è disattivato. */
  notes?: PostNote[];
  /** Solo i tag del campo dedicato (per ripresentarli in modifica). */
  manual_tags: string[];
  /** Insieme effettivo: manual_tags + hashtag nel testo. Massimo 5 in tutto. */
  tags: string[];
  /** Tassonomia del blog: al più una per post, a differenza dei tag.
   * Assente se il modulo `taxonomy` è disattivato. */
  category?: Category | null;
  /** B9: pubblicazione di appartenenza (al più una) e posizione esplicita del capitolo.
   * Assenti se il modulo `publications` è disattivato. */
  publication?: { id: string; name: string; title: string } | null;
  chapter_order?: number | null;
  /** Modulo wiki (solo Spazi wiki/docs): pagina padre, posizione tra i fratelli, numero di revisioni. */
  parent_id?: string | null;
  position?: number;
  revisions?: number;
  /** Override di Blog.comments_mode per questo post: `null` eredita dal blog.
   * Assente se il modulo `comments` è disattivato. */
  comments_mode?: CommentsMode | null;
  /** comments_mode se impostato, altrimenti quello del blog. Assente se il modulo
   * `comments` è disattivato: in quel caso non esiste la sezione commenti. */
  effective_comments_mode?: CommentsMode;
  /** Override di Blog.search_indexing_enabled/ai_crawling_enabled per questo
   * post: `null` eredita dal blog. */
  search_indexing_enabled: boolean | null;
  ai_crawling_enabled: boolean | null;
  /** Sempre valorizzati: tengono già conto del blocco a cascata se il blog
   * stesso è escluso — un override "true" sul post non può riaprirlo. */
  effective_search_indexing_enabled: boolean;
  effective_ai_crawling_enabled: boolean;
}

export interface Category {
  id: string;
  name: string;
  slug: string;
}

export type NoteKind = "book" | "article" | "web" | "note";

/** Nota a piè di pagina di un post: testo Markdown inline + numero (1-based).
 * Nel corpo del post il riferimento è il marcatore `[idx](#nota-idx)`. */
/** Campi bibliografici opzionali di una nota (modal "Nota" nell'editor,
 * dietro il toggle "Aggiungi dettagli bibliografici") — mai obbligatori, a
 * differenza di `content`. Compatibili BibTeX: `kind` → entrytype, `source`
 * → publisher/journal/organization a seconda del tipo, `issued` → year/date
 * (stringa libera, non un tipo data: non tutte le fonti hanno un anno o una
 * data ISO completa). */
export interface StructuredNoteFields {
  title: string | null;
  author: string | null;
  kind: NoteKind | null;
  source: string | null;
  issued: string | null;
  isbn: string | null;
  doi: string | null;
  url: string | null;
  page: string | null;
}

export interface PostNote extends StructuredNoteFields {
  idx: number;
  content: string;
}

export const MAX_NOTE_LENGTH = 2000;
export const MAX_NOTE_TITLE_LENGTH = 300;
export const MAX_NOTE_AUTHOR_LENGTH = 300;
export const MAX_NOTE_ISBN_LENGTH = 32;
export const MAX_NOTE_DOI_LENGTH = 255;
export const MAX_NOTE_PAGE_LENGTH = 32;
export const MAX_NOTE_SOURCE_LENGTH = 300;
export const MAX_NOTE_ISSUED_LENGTH = 32;
export const MAX_NOTE_URL_LENGTH = 2000;

export interface BibliographyCitation {
  post_title: string;
  post_slug: string;
  permalink: string;
  locale: string;
  idx: number;
  /** `published_at` of the post; null if unpublished. */
  used_at: string | null;
}

export interface BibliographyEntry extends StructuredNoteFields {
  content: string;
  citations: BibliographyCitation[];
}

/** Pubblicazioni (B9, mockup 2d/3g). */
export interface Publication {
  id: string;
  name: string;
  title: string;
  description: string | null;
  chapters_total: number;
  chapters_published: number;
  created_at: string;
}

export interface Chapter {
  n: number;
  post_id: string;
  slug: string;
  title: string;
  locale: string;
  status: PostStatus;
  published_at: string | null;
  permalink: string;
  reading_minutes: number;
  is_public: boolean;
}

export interface PublicationDetail extends Publication {
  chapters: Chapter[];
}

/** Libreria note del blog (B8, mockup 3b). */
export interface NoteUsage {
  post_id: string;
  post_slug: string;
  post_title: string;
  idx: number;
}

export interface BlogNote {
  id: string;
  content: string;
  kind: NoteKind;
  url: string | null;
  // Compatibilità BibTeX (vedi StructuredNoteFields) — stessi campi
  // facoltativi delle note di post, non ancora editabili da NotesTab.tsx.
  title: string | null;
  author: string | null;
  source: string | null;
  issued: string | null;
  isbn: string | null;
  doi: string | null;
  page: string | null;
  created_at: string;
  updated_at: string;
  used_in: NoteUsage[];
  possible_duplicates: string[];
}

/** CLAUDE.md #4: come BibliographyCitation, ma con la data di pubblicazione
 * invece del numero della nota — usata da media e link. */
export interface ContentCitation {
  post_title: string;
  post_slug: string;
  permalink: string;
  locale: string;
  used_at: string | null;
}

/** Library metadata of an image shown by public content. */
export interface ImageMetadata {
  title: string;
  caption: string | null;
  alt_text: string;
}

/** Keyed by the image URL as the content writes it. */
export type ImageMetadataMap = Record<string, ImageMetadata>;

export interface MediaBibliographyEntry {
  url: string;
  /** Alt written in the content, otherwise the library value. */
  alt_text: string;
  title?: string;
  caption?: string | null;
  categories: SensitivityCategory[];
  is_sensitive: boolean;
  /** Own tags of the library image. */
  tags: string[];
  /** Tags of the visible posts cited here, without the own tags. */
  inherited_tags: string[];
  citations: ContentCitation[];
}

export interface LinkBibliographyEntry {
  url: string;
  link_text: string;
  citations: ContentCitation[];
}

export const MAX_TAGS_PER_POST = 5;
export const MAX_FALLBACK_LANGUAGES = 5;

export interface TrendingTag {
  tag: string;
  post_count: number;
}

export interface PostTranslationSummary {
  id: string;
  locale: string;
  slug: string;
  status: PostStatus;
}

export interface PageTranslationSummary {
  id: string;
  locale: string;
  slug: string;
  is_published: boolean;
}

export type CommentStatus = "pending" | "approved" | "rejected";

export interface Comment {
  id: string;
  post_id: string;
  /** Risposta a un altro commento dello stesso post; `null` per un commento
   * di primo livello. */
  parent_id: string | null;
  author_id: string | null;
  author_display_name: string;
  /** Avatar dell'autore registrato, se impostato — null per commenti anonimi. */
  author_avatar_url: string | null;
  status: CommentStatus;
  content: string;
  created_at: string;
  /** B4: segnalato ai moderatori di piattaforma dal proprietario/mediatore. */
  reported_to_platform: boolean;
  report_note: string | null;
}

/** B4: voce della lista dei bloccati di un blog. */
export interface BlockedAuthor {
  id: string;
  label: string;
  is_anonymous: boolean;
  note: string | null;
  created_at: string;
}

/** Libreria media del blog (B7, mockup 3c). */
/** Kind of a reference to a media file (`used_in[].kind`, crates/noct-media/api.toml). */
export type MediaUsageKind =
  | "post"
  | "post_cover"
  | "revision"
  | "blog_cover"
  | "blog"
  | "blog_config"
  | "page"
  | "publication"
  | "note"
  | "comment"
  | "sandbox"
  | "newsletter"
  | "branding"
  | "legal"
  | "site_text"
  | "avatar"
  | "profile";

/** One reference to a media file. Every field but `kind` is null for a blog the viewer
 * does not belong to, and the `post_*` fields are null when the reference is not a post. */
export interface MediaUsage {
  kind: MediaUsageKind;
  title: string | null;
  link: string | null;
  post_id: string | null;
  post_slug: string | null;
  post_title: string | null;
  permalink: string | null;
}

export interface MediaFile {
  id: string;
  url: string;
  content_type: string;
  size_bytes: number;
  alt_text: string;
  title: string;
  caption: string | null;
  categories: SensitivityCategory[];
  /** Own tags, sorted. */
  tags: string[];
  /** Tags of the posts that use the image (own blogs only), without the own tags. */
  inherited_tags: string[];
  is_sensitive: boolean;
  uploader_username: string | null;
  created_at: string;
  used_in: MediaUsage[];
}

export interface MediaLibrary {
  items: MediaFile[];
  total_bytes: number;
}

/** Crop area as fractions (0..1) of the image after rotation and flips. */
export interface MediaCrop {
  x: number;
  y: number;
  width: number;
  height: number;
}

/** POST /blogs/{slug}/media/{id}/edit. Every field is optional; at least one must change the image.
 * Order on the server: EXIF orientation, rotate (clockwise), flip, crop. */
export interface MediaEditPayload {
  rotate?: 0 | 90 | 180 | 270;
  flip_horizontal?: boolean;
  flip_vertical?: boolean;
  crop?: MediaCrop;
  use_as_cover?: boolean;
}

/** The copy created by the edit. */
export interface MediaEditResult {
  url: string;
  is_sensitive: boolean;
  media_id: string | null;
}

/** POST /blogs/{slug}/media/delete: result per requested id. */
export interface MediaBulkDeleteBlocked {
  id: string;
  reason: "in_use" | "not_found";
  used_in: MediaUsage[];
}

export interface MediaBulkDeleteResult {
  deleted: string[];
  blocked: MediaBulkDeleteBlocked[];
}

/** GET /blogs/{slug}/comments — moderazione trasversale nel dashboard:
 * commenti di tutti i post del blog, ciascuno con titolo/slug del post. */
export interface BlogComment extends Comment {
  post_title: string;
  post_slug: string;
}

/** Solo per il proprietario (GET /users/me/follow-stats, CLAUDE.md #8):
 * l'unico posto dove identità reale e alias di blog compaiono insieme, per
 * sapere quante persone lo seguono in tutto sotto qualunque identità. */
export interface BlogFollowerCount {
  blog_slug: string;
  blog_title: string;
  alias: string | null;
  followers: number;
}

export interface FollowStats {
  user_followers: number;
  blogs: BlogFollowerCount[];
  total_followers: number;
}

export interface Page {
  id: string;
  /** `null` = pagina del sito principale; valorizzato = pagina di un blog. */
  blog_id: string | null;
  slug: string;
  locale: string;
  translation_group_id: string;
  title: string;
  content: string;
  is_published: boolean;
  created_at: string;
  /** Permalink pubblico: `/p/{slug}` (piattaforma) o `/{blog_slug}/pagina/{slug}` (blog). */
  permalink: string | null;
  /** Mirror di Blog.mentions_enabled (sempre true per le pagine di piattaforma). */
  mentions_enabled: boolean;
  /** Single page only. */
  image_metadata?: ImageMetadataMap;
}

export interface SocialLink {
  id: string;
  /** Chiave di piattaforma (vedi lib/social-platforms.tsx), non più un'etichetta libera. */
  label: string;
  url: string;
  position: number;
}

/** Sigillo di verifica del profilo (stile Bluesky/Instagram/Twitter),
 * CLAUDE.md #5: "none" se mai assegnato. Solo "bronze" ha oggi una logica
 * reale che lo assegna (dominio custom verificato via DNS) — silver/gold/blue
 * sono riservati per future integrazioni. */
export type VerificationTier = "none" | "bronze" | "silver" | "gold" | "blue";

export interface Profile {
  username: string;
  bio: string | null;
  first_name: string | null;
  last_name: string | null;
  /** Alias pubblico globale, alternativo a username / nome e cognome. */
  display_name: string | null;
  /** Cosa mostrare come nome autore sui propri post (se il blog non impone un alias). */
  post_author_name_style: PostAuthorNameStyle;
  country: string | null;
  native_language: string | null;
  fallback_languages: string[];
  /** Chiavi canoniche (blocco "interessi utente"), al più 5 — risolvere
   * l'etichetta nella lingua corrente tramite `GET /api/v1/interests`. */
  interests: string[];
  avatar_url: string | null;
  social_links: SocialLink[];
  created_at: string;
  verification_tier: VerificationTier;
  /** Dominio custom, presente solo se verificato con successo. */
  custom_domain: string | null;
  /** ID fediverse placeholder (CLAUDE.md #5): calcolati, non federati. */
  atproto_did: string;
  activitypub_actor_id: string;
}

export type PendingEmailChangeStage = "awaiting_old_confirmation" | "awaiting_new_confirmation";

export interface PendingEmailChange {
  new_email: string;
  stage: PendingEmailChangeStage;
}

export type CustomDomainStatus = "pending" | "verified" | "failed";

export interface DomainVerificationInstructions {
  txt_record_name: string;
  txt_record_value: string;
}

export interface DomainOut {
  domain: string;
  status: CustomDomainStatus;
  txt_record_name: string;
  txt_record_value: string;
}

/** Profilo privato del proprietario (`GET /users/me`) — a differenza di
 * `Profile` (pubblico, `GET /users/{username}`) include l'email e lo stato
 * di cooldown/verifica in corso, mai esposti ad altri utenti. */
export interface MeProfile extends Profile {
  email: string;
  username_changed_at: string | null;
  next_username_change_allowed_at: string | null;
  pending_email_change: PendingEmailChange | null;
  domain_pending_verification: string | null;
  domain_status: CustomDomainStatus | null;
  domain_verification_instructions: DomainVerificationInstructions | null;
  /** Opt-out dalla directory pubblica utenti (`GET /users`), attivo (listato) di default. */
  directory_listed: boolean;
}

/** Response of `POST /admin/users`; `generated_password` is returned once, only when no password was sent. */
export interface CreatedUser {
  id: string;
  username: string;
  email: string;
  platform_role: PlatformRole;
  is_active: boolean;
  generated_password: string | null;
}

export interface AdminUser {
  id: string;
  username: string;
  email: string;
  platform_role: PlatformRole;
  is_active: boolean;
  mfa_enabled: boolean;
  created_at: string;
  /** Blog di proprietà. */
  blogs_count: number;
  /** Ultimo uso di una sessione di refresh; `null` se mai usata. */
  last_seen_at: string | null;
}

export interface ServiceStatus {
  name: string;
  status: "ok" | "down" | "unconfigured";
  detail?: string | null;
}

/** `GET /admin/overview` (mockup 5d). */
export interface AdminOverview {
  users_total: number;
  users_new_7d: number;
  blogs_total: number;
  blogs_suspended: number;
  posts_published: number;
  queue_pending_comments: number;
  queue_posts_in_review: number;
  queue_hidden_posts: number;
  queue_open_reports: number;
  audit_today: number;
  services: ServiceStatus[];
  deployment_mode: "solo" | "platform";
  /** Aggregates for the monitoring card; each value is null when unavailable. */
  monitoring: {
    enabled: boolean;
    outbox_pending: number | null;
    outbox_oldest_age_seconds: number | null;
    dlq_messages: number | null;
  };
}

/** `GET /users/{username}/comments`: commenti approvati firmati con lo username. */
export interface PublicComment {
  id: string;
  content: string;
  created_at: string;
  post_title: string;
  permalink: string;
}

/** Elenco di piattaforma (dashboard/blog, riservato ad Amministratore/Super
 * Admin) — distinto da `Blog`, che include tutti i campi di gestione del
 * proprio blog non necessari qui. */
export interface AdminBlog {
  id: string;
  slug: string;
  title: string;
  owner_username: string;
  visibility: BlogVisibility;
  is_suspended: boolean;
  is_paused: boolean;
  deleted_at: string | null;
  created_at: string;
  posts_count: number;
  reports_open: number;
}

/** `POST /api/v1/admin/blogs`: a space that an administrator creates for a registered user. */
export interface AdminBlogCreate {
  slug: string;
  title: string;
  /** Email or username of an active account. */
  owner: string;
  kind?: SpaceKind;
  visibility?: BlogVisibility;
}

export type ReportReason = "spam" | "abuse" | "illegal" | "other";
export type BlogAdminAction = "suspend" | "restore" | "hide_reported_posts" | "deactivate_owner" | "dismiss";

/** Segnalazione di un lettore (B5), come vista dal pannello admin. */
export interface ReportDetail {
  id: string;
  target_type: "blog" | "post";
  target_id: string;
  post_slug: string | null;
  post_title: string | null;
  reason: ReportReason;
  note: string | null;
  reporter_username: string;
  created_at: string;
}

export interface BlogReports {
  blog: AdminBlog;
  owner_mfa_enabled: boolean;
  owner_email_domain: string;
  reports: ReportDetail[];
}

/** Elenco di piattaforma (admin/moderazione, riservato ad
 * Amministratore/Super Admin) — a differenza di `Post`, include i tre stati
 * possibili (`PostStatus` sopra ne definisce solo due, per l'uso corrente
 * negli altri punti dell'app) e i soli campi utili a moderare, non l'intero
 * contenuto del post. */
export interface AdminPost {
  id: string;
  title: string;
  slug: string;
  blog_slug: string;
  blog_title: string;
  author_username: string;
  status: "draft" | "pending_review" | "published";
  is_hidden: boolean;
  published_at: string | null;
  created_at: string;
  reports_open: number;
}

export const ADMIN_POST_STATUS_LABELS: Record<AdminPost["status"], string> = {
  draft: "Bozza",
  pending_review: "In revisione",
  published: "Pubblicato",
};

/** GET /admin/comments (admin/moderazione-commenti, ROADMAP.md §1):
 * come `BlogComment`, ma su tutti i blog della piattaforma — riservato ad
 * Amministratore/Super Admin/Moderatore, non solo a proprietario/mediatore
 * del singolo blog. */
export interface AdminComment extends BlogComment {
  blog_id: string;
  blog_slug: string;
  blog_title: string;
  reported_at: string | null;
}

export type AuditActorType = "user" | "core_token" | "user_token" | "system" | "anonymous";
/** Canale da cui è partita l'azione, calcolato server-side da `actor_type`
 *. */
export type AuditChannel = "web" | "api" | "system";

/** `GET /api/v1/admin/audit-log` (admin/registro). Registro append-only
 * delle azioni sensibili; solo gli eventi ancora nel database (quelli oltre
 * la retention sono archiviati su storage). */
export interface AuditLogEntry {
  id: string;
  occurred_at: string;
  actor_type: AuditActorType;
  channel: AuditChannel;
  actor_id: string | null;
  actor_label: string | null;
  action: string;
  target_type: string | null;
  target_id: string | null;
  blog_id: string | null;
  ip: string | null;
  user_agent: string | null;
  payload: Record<string, unknown>;
}

/** Azioni note del registro di audit (`crates/noct-audit` e
 * chiamanti): solo gli identificativi, l'etichetta è in
 * `messages/{it,en}.json` → `AdminAuditLog.action.<entità>.<evento>`
 * (navigazione a percorso annidato sullo stesso punto dell'id). Un'azione
 * non elencata qui (o senza etichetta tradotta) resta mostrata per intero —
 * vedi `admin/registro/page.tsx::actionLabel`. */
export const AUDIT_ACTIONS: string[] = [
  "auth.login",
  "auth.login_failed",
  "user.role_change",
  "user.activated",
  "user.deactivated",
  "user.account_deleted",
  "blog.suspended",
  "blog.unsuspended",
  "blog.invitation_created",
  "blog.invitation_accepted",
  "blog.invitation_declined",
  "blog.invitation_revoked",
  "blog.member_role_changed",
  "blog.member_removed",
  "post.hidden",
  "post.unhidden",
  "comment.approved",
  "comment.rejected",
  "api_token.created",
  "api_token.revoked",
  "page.created",
  "page.updated",
  "page.deleted",
];

export const AUDIT_CHANNELS: AuditChannel[] = ["web", "api", "system"];

/** `/api/v1/tokens` (dashboard/token). Non include mai il valore in chiaro né
 * l'hash: quello arriva solo nella risposta di creazione (`token`), una
 * sola volta. */
export interface ApiToken {
  id: string;
  name: string;
  token_prefix: string;
  owner_type: "core" | "user";
  created_at: string;
  last_used_at: string | null;
  expires_at: string | null;
  revoked_at: string | null;
}

export interface ApiTokenCreated {
  id: string;
  name: string;
  token: string;
  token_prefix: string;
}

/** `GET /api/v1/config`, pubblico: per sapere se nascondere le sezioni
 * multi-utente (admin/utenti) in modalità "solo" senza dover già avere
 * una sessione. */
export interface InstanceConfig {
  deployment_mode: "solo" | "platform";
  /** Site key pubblica di Cloudflare Turnstile (mai la secret key): `null`
   * se l'istanza non ha il captcha configurato — in quel caso i commenti
   * aperti a tutti non sono selezionabili (vedi CommentsMode). */
  turnstile_site_key: string | null;
  /** Funzioni sperimentali attive (`wiki`, `docs`): decidono quali tipi di Spazio si possono creare. */
  experimental_features: string[];
  /** B6: valori pubblici di platform_config. */
  default_locale: string;
  registration_mode: "open" | "invite" | "closed";
  sso_providers: string[];
  /** Slug del blog primario (solo, `NOCT_DEPLOYMENT_MODE=solo`): le sue pagine post stanno su `/post/{slug}`. `null` se non impostato o in platform. */
  primary_blog_slug: string | null;
  /** Solo only: true when reader sign-up is on and SMTP and a captcha secret are set. */
  reader_signup_enabled?: boolean;
}

export type SmtpSecurity = "none" | "starttls" | "tls";
export type SmtpTestError = "dns" | "connect" | "tls" | "auth" | "rejected" | "other";

/** SMTP settings fields shared by the site and by blog/user settings. The password is never returned. */
export interface SmtpSettingsView {
  host: string | null;
  port: number | null;
  security: SmtpSecurity | null;
  user: string | null;
  from: string | null;
  password_set: boolean;
  can_save: boolean;
  problem: "secrets_unreadable" | "invalid_data" | null;
  updated_at: string | null;
}

/** `GET/PUT /admin/settings/smtp`, super admin only. */
export interface AdminSmtpSettings extends SmtpSettingsView {
  source: "web" | "env" | "none";
  insecure: boolean;
}

/** `PUT` and test body. `password`: omitted keeps the saved one, `null` removes it. */
export interface SmtpSettingsPayload {
  host: string;
  port: number;
  security: SmtpSecurity;
  user: string | null;
  from: string;
  password?: string | null;
}

/** `GET/PUT /blogs/{slug}/newsletter/smtp` and `/me/newsletter/smtp`. */
export interface TenantSmtpSettings extends SmtpSettingsView {
  configured: boolean;
  /** Blogs only: settings saved by a previous owner exist and are ignored. */
  stale: boolean;
  /** False when the platform switch is off: only read and delete work. */
  allowed: boolean;
  /** True when `security: "none"` can be saved, tested and used. */
  plaintext_allowed: boolean;
}

export interface SmtpTestResult {
  ok: boolean;
  error: SmtpTestError | null;
}

export interface StorageWarning {
  code: "public_read_unavailable" | "audit_publicly_readable";
  bucket: string;
}

/** `GET/PUT /admin/settings/storage`, super admin only. The secret is never returned. */
export interface AdminStorageSettings {
  source: "web" | "env";
  /** `localstorage`: only `public_url` and the bucket names are set. */
  backend: "s3" | "localstorage";
  endpoint_url: string | null;
  region: string | null;
  access_key_id: string | null;
  public_url: string | null;
  bucket_avatars: string | null;
  bucket_content: string | null;
  bucket_audit: string | null;
  secret_set: boolean;
  can_save: boolean;
  /** False while the server does not use the saved storage yet. */
  applied: boolean;
  objects_present: boolean;
  problem: "secrets_unreadable" | "invalid_data" | null;
  updated_at: string | null;
  warnings: StorageWarning[];
}

/** `PUT` and test body. An omitted secret keeps the saved one (same endpoint and key id only). */
export interface StorageSettingsPayload {
  endpoint_url: string | null;
  region: string | null;
  access_key_id: string;
  public_url: string | null;
  bucket_avatars: string;
  bucket_content: string;
  bucket_audit: string;
  secret_access_key?: string;
}

export interface StorageTestResult {
  ok: boolean;
  error: "dns" | "bucket" | "write" | "read" | "delete" | "timeout" | null;
  bucket: string | null;
  warnings: StorageWarning[];
}

/** State of a saved settings record. Secrets are write-only: only `secret_set` is returned. */
export interface SecretSettingsState {
  source: "web" | "env" | "none";
  secret_set: boolean;
  problem: "secrets_unreadable" | "invalid_data" | null;
  updated_at: string | null;
}

export interface SettingsSectionFlags {
  can_save: boolean;
  /** False while the module is disabled: saved values apply when it is enabled. */
  module_enabled: boolean;
}

/** `GET/PUT /admin/settings/turnstile`, super admin only. */
export interface AdminTurnstileSettings extends SecretSettingsState, SettingsSectionFlags {
  site_key: string | null;
}

/** `PUT` body. An omitted secret keeps the saved one (same site key only). */
export interface TurnstileSettingsPayload {
  site_key: string;
  secret_key?: string;
}

export type SsoProviderName = "google" | "microsoft" | "github" | "linkedin";

export interface AdminSsoProvider extends SecretSettingsState {
  provider: SsoProviderName;
  client_id: string | null;
}

/** `GET /admin/settings/sso` and `PUT .../sso/{provider}`. */
export interface AdminSsoSettings extends SettingsSectionFlags {
  providers: AdminSsoProvider[];
}

/** `PUT` body. An omitted secret keeps the saved one (same client id only). */
export interface SsoProviderPayload {
  client_id: string;
  client_secret?: string;
}

/** `GET/PUT /admin/settings/backup-s3`. */
export interface AdminBackupSettings extends SecretSettingsState, SettingsSectionFlags {
  bucket: string | null;
  endpoint_url: string | null;
  region: string | null;
  access_key_id: string | null;
  contains_personal_data: boolean;
  notice: string;
}

/** `PUT` and test body. An omitted secret keeps the saved one (all other fields unchanged only). */
export interface BackupSettingsPayload {
  bucket: string;
  endpoint_url: string | null;
  region: string | null;
  access_key_id: string;
  secret_access_key?: string;
}

export interface BackupTestResult {
  ok: boolean;
  error: "dns" | "write" | "delete" | "timeout" | null;
  contains_personal_data: boolean;
  notice: string;
}

/** `GET/PATCH /admin/config` (B6, mockup 5f), solo super admin. */
export interface PlatformConfig {
  default_locale: string;
  registration_mode: "open" | "invite" | "closed";
  sso_providers: string[];
  sso_configured: string[];
  mfa_required_for_admins: boolean;
  reserved_blog_names: string[];
  reserved_builtin: string[];
  moderation_threshold: number;
  max_blogs_per_user: number;
  anonymous_comments_allowed: boolean;
  /** Solo only: lets visitors sign up as readers (needs SMTP and a captcha). */
  reader_signup_enabled?: boolean;
  /** Giorni di conservazione degli eventi in audit_log prima della
   * cancellazione periodica (app/workers/audit_maintenance.py::prune). */
  audit_retention_days: number;
  /** Footer mostrato su ogni pagina pubblica, di piattaforma e di ogni blog
   * (Markdown libero, immagini/link inclusi). Colonne 1/2 sono il default,
   * sovrascrivibile per singolo blog in BlogConfig.footer; colonna 3 e
   * bottom bar sono sempre e solo di piattaforma. `null` = vuota. */
  footer_column1_markdown: string | null;
  footer_column2_markdown: string | null;
  footer_column3_markdown: string | null;
  footer_bottom_bar_markdown: string | null;
  /** Elenco completo (sostituisce, non aggiunge) — vedi `Interest` sotto. */
  interests: Interest[];
  /** Spazio massimo per blog (media + backup), in MB; `null` = nessun limite. */
  max_blog_storage_mb: number | null;
  /** Email/username che assegnano il sigillo ORO (sostenitori). */
  verification_gold_identifiers: string[];
  /** Email/username/domini che assegnano il sigillo ARGENTO (verificati a mano). */
  verification_silver_identifiers: string[];
  /** Domini email che assegnano il sigillo BLU, in aggiunta a quello della piattaforma stessa. */
  verification_blue_domains: string[];
  updated_at: string | null;
  infrastructure: PlatformInfrastructure;
}

/** Read-only summary of the `NOCT_*` environment (`infrastructure` block of `GET /admin/config`). Never secrets. */
export interface PlatformInfrastructure {
  deployment_mode: "solo" | "platform" | string;
  instance_fqdn: string | null;
  storage_backend: "s3" | "localstorage" | string;
  s3_endpoint_url?: string | null;
  moderation_service: boolean;
  smtp: boolean;
  /** A captcha secret key is set (the value is never returned). */
  captcha?: boolean;
  nats: boolean;
  redis: boolean;
  subdomains_enabled: boolean;
  worker_inline: boolean;
  local_storage_public_url?: string | null;
  /** Active modules. */
  modules: string[];
  bus: "memory" | "nats" | string;
  cache: "memory" | "redis" | string;
}

/** Voce di `GET /api/v1/interests` (blocco "interessi utente"): tag fisso
 * multilingua, chiave canonica non linguistica + un'etichetta per lingua.
 * Il frontend risolve la lingua corrente da sé (fallback a `key`). */
export interface Interest {
  key: string;
  translations: Record<string, string>;
}

export type GdprRequestType = "export" | "deletion";
export type GdprRequestStatus = "open" | "approved" | "completed" | "rejected";

export interface GdprRequest {
  id: string;
  username: string;
  type: GdprRequestType;
  status: GdprRequestStatus;
  deadline_at: string;
  note: string | null;
  created_by_username: string | null;
  approved_by_username: string | null;
  approved_at: string | null;
  completed_at: string | null;
  created_at: string;
}

export interface ApiError {
  detail: string;
}

/** Porzione di testo evidenziata e salvata da un lettore su un post
 * pubblicato — raccolta unificata in /dashboard/frammenti. Non supera mai il
 * 15% del testo del post (vinto lato client alla selezione, ricontrollato
 * lato server). */
export interface PostFragment {
  id: string;
  post_id: string;
  text: string;
  /** Scelto al salvataggio, modificabile ex-post: pubblico = visibile ad
   * altri utenti iscritti alla piattaforma, mai a visitatori anonimi. */
  is_public: boolean;
  created_at: string;
}

export const MAX_FRAGMENT_RATIO = 0.15;

export interface FragmentCollectionEntry {
  id: string;
  text: string;
  is_public: boolean;
  created_at: string;
  post_title: string;
  author_display_name: string;
  /** Permalink pubblico /{blog}/{slug} del post di provenienza. */
  permalink: string;
}

/** Viste aggregate "tutti i miei blog" (modules/fragments,
 * sezione dedicata in fondo al file): stessa forma degli equivalenti
 * per-blog, con l'attribuzione del blog di appartenenza per riga (`blog_slug`/
 * `blog_title`). Vista autore, mai filtrata dalla visibilità pubblica. */
/** Same shape as `MediaUsage`, kept as an alias for the user-wide media list. */
export type MyMediaUsage = MediaUsage;

export interface MyMediaFile {
  id: string;
  url: string;
  content_type: string;
  size_bytes: number;
  alt_text: string;
  title: string;
  caption: string | null;
  categories: SensitivityCategory[];
  /** Own tags, sorted. */
  tags: string[];
  /** Tags of the posts that use the image (own blogs only), without the own tags. */
  inherited_tags: string[];
  is_sensitive: boolean;
  uploader_username: string | null;
  created_at: string;
  used_in: MediaUsage[];
  blog_slug: string;
  blog_title: string;
}

export interface MyPublication {
  id: string;
  name: string;
  title: string;
  description: string | null;
  chapters_total: number;
  chapters_published: number;
  created_at: string;
  blog_slug: string;
  blog_title: string;
}

export interface MyContentCitation {
  post_title: string;
  post_slug: string;
  permalink: string;
  locale: string;
  used_at: string | null;
  blog_slug: string;
  blog_title: string;
}

export interface MyLinkBibliographyEntry {
  url: string;
  link_text: string;
  citations: MyContentCitation[];
}

export interface MyBibliographyCitation {
  post_title: string;
  post_slug: string;
  permalink: string;
  locale: string;
  idx: number;
  /** `published_at` of the post; null if unpublished. */
  used_at: string | null;
  blog_slug: string;
  blog_title: string;
}

export interface MyBibliographyEntry extends StructuredNoteFields {
  content: string;
  citations: MyBibliographyCitation[];
}

/** Newsletter/mailing-list: iscrizione
 * pubblica a doppio opt-in per un blog (`blog_id` valorizzato) o per il
 * digest di piattaforma (`blog_id` null). */
export type NewsletterCampaignKind = "post_notification" | "manual";

/** `scheduled` non implica un invio automatico: nessuno scheduler esiste
 * ancora lato backend, resta così finché non arriva un invio manuale o un
 * worker futuro — non presentarlo in UI come "verrà inviata il...". */
export type NewsletterCampaignStatus = "draft" | "scheduled" | "sending" | "sent" | "canceled" | "failed";

export interface NewsletterStats {
  pending: number;
  confirmed: number;
  unsubscribed: number;
}

/** Configurazione delle campagne: nome
 * mittente e banner mostrati nell'email HTML, oltre all'avviso automatico
 * per blog. PATCH è tri-state: un campo omesso lascia il valore invariato,
 * `null` lo azzera esplicitamente. */
export interface NewsletterSettings {
  newsletter_auto_notify_enabled: boolean;
  newsletter_sender_name: string | null;
  newsletter_banner_url: string | null;
  newsletter_banner_alt_text: string;
}

export type NewsletterSettingsUpdate = Partial<{
  newsletter_auto_notify_enabled: boolean | null;
  newsletter_sender_name: string | null;
  newsletter_banner_url: string | null;
  newsletter_banner_alt_text: string | null;
}>;

/** Come NewsletterSettings, per il digest di piattaforma (blog_id=None):
 * nessun newsletter_auto_notify_enabled. */
export interface AdminNewsletterSettings {
  /** Blogs and users can save their own SMTP (platform; super admin only to change). */
  custom_smtp_allowed: boolean;
  /** Blog and personal SMTP may use no encryption (super admin only to change). */
  custom_smtp_plaintext_allowed: boolean;
  newsletter_sender_name: string | null;
  newsletter_banner_url: string | null;
  newsletter_banner_alt_text: string;
}

export type AdminNewsletterSettingsUpdate = Partial<{
  custom_smtp_allowed: boolean;
  custom_smtp_plaintext_allowed: boolean;
  newsletter_sender_name: string | null;
  newsletter_banner_url: string | null;
  newsletter_banner_alt_text: string | null;
}>;

/** Modificabile/annullabile solo mentre `status === "scheduled"` (backend
 * app/api/v1/newsletter.py::_require_editable_campaign) — tri-state solo su
 * `scheduled_at`: omesso lascia invariato, `null` o nel passato converte la
 * campagna in invio immediato. */
export type NewsletterCampaignUpdate = Partial<{
  subject: string;
  body_markdown: string;
  scheduled_at: string | null;
}>;

export interface NewsletterCampaign {
  id: string;
  blog_id: string | null;
  kind: NewsletterCampaignKind;
  post_id: string | null;
  subject: string;
  body_markdown: string | null;
  status: NewsletterCampaignStatus;
  scheduled_at: string | null;
  sent_at: string | null;
  recipient_count: number;
  failed_count: number;
  created_at: string;
}

/** Una pagina dell'indice di uno Spazio wiki/docs, in ordine di lettura (`depth` da 0). */
export interface OutlineNode {
  id: string;
  slug: string;
  title: string;
  locale: string;
  status: PostStatus;
  parent_id: string | null;
  position: number;
  depth: number;
  is_visible: boolean;
}

export interface RevisionSummary {
  revision: number;
  title: string;
  editor: string | null;
  summary: string | null;
  size: number;
  created_at: string;
}

export interface RevisionDetail {
  revision: number;
  title: string;
  content: string;
  editor: string | null;
  summary: string | null;
  created_at: string;
}

export interface DiffHunk {
  op: "equal" | "insert" | "delete";
  text: string;
}

export interface RevisionDiff {
  from: number;
  to: number;
  hunks: DiffHunk[];
}

export interface Backlink {
  id: string;
  slug: string;
  title: string;
  locale: string;
}

/** Sincronizzazione Git di uno Spazio (`GET /blogs/{slug}/git-sync`). Il token non viene mai restituito. */
export interface GitSyncStatus {
  configured: boolean;
  remote_url: string | null;
  branch: string | null;
  username: string | null;
  auth_method: "https" | "ssh" | null;
  has_secret: boolean;
  /** Solo `ssh`: chiave di deploy da registrare presso il provider con permesso di scrittura. */
  ssh_public_key: string | null;
  /** Solo `ssh`: impronte SHA256 della chiave dell'host fissata alla configurazione. */
  ssh_host_fingerprints: string[];
  include_drafts: boolean;
  enabled: boolean;
  last_status: "running" | "ok" | "unchanged" | "error" | null;
  last_run_at: string | null;
  last_error: string | null;
  last_commit: string | null;
  last_pages: number | null;
}

/** Host SSH di cui la piattaforma conosce le impronte attese (`GET /admin/git-sync/known-hosts`). */
export interface KnownHost {
  host: string;
  port: number;
  fingerprints: string[];
  note: string | null;
  updated_at: string;
}

/** Nodo della mappa dei collegamenti (`GET /graph`). I campi extra dipendono dal tipo. */
export interface GraphNode {
  id: string;
  type: "blog" | "post" | "tag" | "category";
  label: string;
  /** post */
  blog?: string;
  slug?: string;
  locale?: string;
  status?: string;
  published_at?: string | null;
  /** post: percorso pubblico `/{blog}/{slug}` */
  path?: string;
  /** blog */
  kind?: "blog" | "wiki" | "docs";
  /** tag */
  tag?: string;
}

export interface GraphEdge {
  source: string;
  target: string;
  /** `in`: post → Spazio · `tag` · `category` · `link`: post → post */
  type: "in" | "tag" | "category" | "link";
  /** solo `link`: `url` (link nel testo) o `wiki` (`[[pagina]]`) */
  via?: "url" | "wiki";
}

export interface GraphData {
  /** `space`: la mappa pubblica di un solo Spazio (`GET /blogs/{slug}/graph`). */
  scope: "mine" | "platform" | "space";
  nodes: GraphNode[];
  edges: GraphEdge[];
  truncated: boolean;
}

export type LegalDocKey = "privacy" | "cookie";

/** Un documento legale in una lingua, come elencato da `GET /admin/legal`. */
export interface LegalDocSummary {
  doc: LegalDocKey;
  locale: string;
  title: string;
  customized: boolean;
  published: boolean;
  /** testo, dati o funzioni attive cambiati dopo l'ultima pubblicazione */
  stale: boolean;
  /** variabili usate ma vuote: bloccano la pubblicazione */
  missing: string[];
  /** errori del modello (variabile o condizione inesistente, blocchi non chiusi) */
  issues: string[];
  has_template: boolean;
  published_at: string | null;
  updated_at: string;
}

export interface LegalDoc extends LegalDocSummary {
  /** sorgente: Markdown con `{{variabili}}` e `{{#if funzione}}` */
  content: string;
  /** testo risolto, quello che si pubblica */
  rendered: string;
  default_content: string | null;
}

export interface LegalOverview {
  /** dati del titolare già inseriti (i campi vuoti non compaiono; `minimum_age` è un numero in testo) */
  settings: Record<string, string>;
  /** valori dedotti dall'installazione */
  values: Record<string, string>;
  /** funzioni attive rilevate */
  flags: Record<string, boolean>;
  documents: LegalDocSummary[];
  template_locales: string[];
}

export interface LegalLink {
  doc: LegalDocKey;
  slug: string;
  locale: string;
  title: string;
}

/** `GET /seo/site`: identità e meta tag del portale nella lingua richiesta (o nella migliore disponibile). */
export interface SeoSite {
  locale: string;
  site_name: string;
  title: string | null;
  description: string | null;
  keywords: string | null;
  noindex: boolean;
  google_verification: string | null;
  bing_verification: string | null;
  yandex_verification: string | null;
  twitter_site: string | null;
  theme_color: string | null;
  extra_meta: { name: string; content: string }[];
  icons: { url: string; sizes: string; type: string }[];
  apple_touch_icon: string | null;
  social_image_url: string | null;
}

export interface SeoLocaleText {
  title: string | null;
  description: string | null;
  keywords: string | null;
}

/** `GET /admin/seo`. */
export interface SeoAdmin {
  branding: {
    site_name: string | null;
    noindex: boolean;
    google_verification: string | null;
    bing_verification: string | null;
    yandex_verification: string | null;
    twitter_site: string | null;
    theme_color: string | null;
    extra_meta: { name: string; content: string }[];
    /** lato (px) → URL della PNG */
    icons: Record<string, string>;
    social_image_url: string | null;
  };
  locales: Record<string, SeoLocaleText>;
}

export interface SitemapEntry {
  path: string;
  updated_at: string | null;
  alternates: { locale: string; path: string }[];
}

export interface SitemapPage {
  total: number;
  noindex: boolean;
  entries: SitemapEntry[];
}

export interface SpaceSitemap {
  slug: string;
  entries: SitemapEntry[];
}

// ---- Federation (module `federation`, super admin) ---------------------------------------------------------------

/** `peer_fqdn`, `message` and block names come from remote instances: render them as plain text only. */
export type FederationMode = "one_way" | "two_way";
export type FederationInstanceKind = "solo" | "platform";
export type FederationLinkState =
  | "pending_out"
  | "pending_in"
  | "active"
  | "rejected"
  | "cancelled"
  | "expired"
  | "revoked";

export type FederationKeyState = "pending" | "active" | "retiring" | "compromised";

export interface FederationKey {
  kid: string;
  state: FederationKeyState;
  dns_name: string;
  txt_value: string;
  created_at: string;
  /** Retiring keys: the day the private key is erased and the TXT can be removed. */
  not_after: string | null;
  /** False when the stored private key does not open with the current `NOCT_SECRETS_KEY`. */
  usable: boolean;
}

export interface FederationSettings {
  kind: FederationInstanceKind;
  accept_solo_joins: boolean;
  limits: {
    max_links: number;
    max_platform_links: number;
    max_solo_links: number;
    max_joins: number;
  };
}

export interface FederationLink {
  id: string;
  peer_fqdn: string;
  direction: "outbound" | "inbound";
  requested_mode: FederationMode;
  mode: FederationMode | null;
  peer_kind: FederationInstanceKind;
  state: FederationLinkState;
  /** This instance answers the searches of the peer. */
  share_out: boolean;
  /** This instance queries the peer. */
  share_in: boolean;
  /** Active and allowed with the current instance kinds. */
  effective: boolean;
  /** This instance asked for two way and got one way. */
  downgraded: boolean;
  /** Outbound: the peer received the request. */
  delivered: boolean;
  message: string | null;
  created_at: string;
  expires_at: string;
  decided_at: string | null;
  /** Reported by the configured resolver (AD flag). Not a validation by Notturni; null when unknown. */
  dnssec: boolean | null;
}

export interface FederationBlock {
  fqdn: string;
  blocked_at: string | null;
}

export interface FederationNotice {
  id: string;
  sender_fqdn: string;
  blocked_fqdn: string;
  state: "proposed" | "confirmed" | "dismissed";
  created_at: string;
  decided_at: string | null;
}

/** One result of `GET /api/v1/federation/search`. Every string comes from a remote instance: render it as plain
 * text only, and check the scheme of `url` before linking it. */
export interface FederationSearchItem {
  /** Name of the instance that sent the item. */
  source: string;
  id: string;
  space: { id: string; slug: string; title: string; kind: string };
  title: string;
  excerpt: string;
  author_display_name: string;
  locale: string;
  published_at: string;
  url: string;
}

export interface FederationSearchPage {
  items: FederationSearchItem[];
  next_cursor: string | null;
  /** Instances that failed or were skipped. */
  partial: string[];
}

export type FederationSharingReason =
  | "deleted"
  | "suspended"
  | "paused"
  | "not_public"
  | "search_indexing_off"
  | "experimental_kind"
  | "owner_changed"
  | "not_enabled";

export interface FederationSpaceSharing {
  /** Choice of the current owner. */
  shared: boolean;
  /** Federated searches can return the public posts of the space now. */
  effective: boolean;
  reason: FederationSharingReason | null;
}

// ---- Directory (module `directory` and the copy kept by module `federation`; super admin, platform only) ----------

/** Registration state of this platform. `failed` can still carry `registered_at` of an earlier success. */
export type DirectoryRegistrationStatus = "disabled" | "pending" | "registered" | "failed";

/** Codes from the directory APIs. Shown through `AdminFederation.directory.codes`; unknown codes show as they are. */
export type DirectoryErrorCode = string;

export interface AdminDirectoryConfig {
  /** Empty = copy and registration disabled. */
  url: string;
  url_error: "url_invalid" | "url_is_local" | null;
  register: boolean;
  description: string;
  languages: string[];
  authority_key: string | null;
  /** True when module `directory` is active on this platform. */
  is_authority: boolean;
}

export interface AdminDirectoryRegistration {
  status: DirectoryRegistrationStatus;
  authority: string | null;
  registered_at: string | null;
  last_attempt_at: string | null;
  last_error: DirectoryErrorCode | null;
}

export interface AdminDirectoryRemoval {
  authority: string;
  last_attempt_at: string | null;
  last_error: DirectoryErrorCode | null;
}

/** The stored copy of a directory snapshot. `age_seconds` counts from `generated_at`. */
export interface AdminDirectoryReplica {
  authority: string;
  seq: number;
  generated_at: string;
  expires_at: string;
  fetched_at: string;
  age_seconds: number;
  stale: boolean;
  entries: number;
}

export interface AdminDirectorySync {
  last_attempt_at: string | null;
  next_attempt_at: string | null;
  last_error: DirectoryErrorCode | null;
}

/** A directory entry. Every string comes from a remote instance: render it as plain text only. */
export interface DirectoryEntry {
  fqdn: string;
  kind: "platform";
  name: string;
  description: string;
  languages: string[];
  protocol_versions: string[];
  keys: { kid: string; pub: string; not_after: string | null }[];
  dnssec: boolean | null;
  software_version: string;
  status: "active" | "unreachable";
  last_verified_at: string | null;
}

export interface AdminDirectory {
  config: AdminDirectoryConfig;
  registration: AdminDirectoryRegistration;
  pending_removals: AdminDirectoryRemoval[];
  replica: AdminDirectoryReplica | null;
  sync: AdminDirectorySync | null;
  entries_source: "authority" | "replica" | null;
  entries: DirectoryEntry[];
}

export interface DirectoryTakeover {
  seq: number;
  previous_authority: string;
  previous_seq: number;
  imported: number;
  skipped_blocked: number;
  skipped_domain_limit: number;
  replica_age_seconds: number;
  replica_expired: boolean;
}
