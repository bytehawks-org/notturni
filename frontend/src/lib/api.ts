import type { SensitivityCategory } from "./content-media";
import { GALLERY_MAX } from "./gallery";
import type {
  AdminBlog,
  AdminBlogCreate,
  AdminComment,
  AdminOverview,
  AdminPost,
  AdminSmtpSettings,
  AdminStorageSettings,
  AdminBackupSettings,
  AdminSsoSettings,
  AdminTurnstileSettings,
  BackupSettingsPayload,
  BackupTestResult,
  SsoProviderName,
  SsoProviderPayload,
  TurnstileSettingsPayload,
  AdminUser,
  CreatedUser,
  ApiToken,
  ApiTokenCreated,
  AdminDirectory,
  DirectoryTakeover,
  FederationBlock,
  FederationKey,
  FederationLink,
  FederationMode,
  FederationNotice,
  FederationSearchPage,
  FederationSpaceSharing,
  FederationSettings,
  AuditChannel,
  AuditLogEntry,
  BibliographyEntry,
  BlockedAuthor,
  Blog,
  BlogAdminAction,
  BlogComment,
  BlogConfig,
  BlogInvitation,
  BlogMember,
  BlogNote,
  BlogOverview,
  BlogReports,
  BlogRole,
  BlogVisibility,
  Backlink,
  GitSyncStatus,
  GraphData,
  LegalDoc,
  SeoAdmin,
  SeoLocaleText,
  LegalDocKey,
  LegalOverview,
  PublicBlog,
  PublicUser,
  KnownHost,
  OutlineNode,
  RevisionDetail,
  RevisionDiff,
  RevisionSummary,
  SpaceDisplayMode,
  SpaceKind,
  Category,
  Comment,
  CommentStatus,
  CommentsMode,
  CurrentUser,
  FollowStats,
  FragmentCollectionEntry,
  GdprRequest,
  GdprRequestStatus,
  GdprRequestType,
  InstanceConfig,
  Interest,
  LinkBibliographyEntry,
  LoginResponse,
  MediaBibliographyEntry,
  MediaBulkDeleteResult,
  MediaEditPayload,
  MediaEditResult,
  MediaFile,
  MediaLibrary,
  MembershipBlog,
  MyBibliographyEntry,
  MyLinkBibliographyEntry,
  MyMediaFile,
  MyPublication,
  AdminNewsletterSettings,
  AdminNewsletterSettingsUpdate,
  NewsletterCampaign,
  NewsletterCampaignUpdate,
  NewsletterSettings,
  NewsletterSettingsUpdate,
  NewsletterStats,
  NoteKind,
  Page,
  PageTranslationSummary,
  DomainOut,
  MeProfile,
  PlatformConfig,
  PlatformRole,
  Post,
  PostAuthorNameStyle,
  PostFragment,
  PostNote,
  PostTranslationSummary,
  Profile,
  PublicComment,
  Publication,
  PublicationDetail,
  ReportReason,
  SessionResponse,
  SmtpSettingsPayload,
  SmtpTestResult,
  TenantSmtpSettings,
  SocialLink,
  StorageSettingsPayload,
  StorageTestResult,
} from "./types";
import type { CoverImageFormat } from "./cover-image";
import { apiUrl } from "./site";
import { askStepUp, dropStepUpToken, type StepUpGrant, stepUpToken } from "./step-up";

export class ApiClientError extends Error {
  status: number;
  /** Machine-readable error code of the API, when it sends one. */
  code?: string;
  constructor(status: number, message: string, code?: string) {
    super(message);
    this.status = status;
    this.code = code;
  }
}

interface RequestOptions {
  method?: string;
  body?: unknown;
  token?: string | null;
  formData?: FormData;
  /** Solo per refresh/logout: cookie di sessione, mai per le altre richieste
   * (autenticate via header Authorization con l'access token in memoria). */
  withCredentials?: boolean;
  /** Annulla la richiesta (es. al cambio della query nel suggeritore di ricerca). */
  signal?: AbortSignal;
  /** HTTP cache mode of `fetch`. */
  cache?: RequestCache;
  /** The route may require step-up: send the token and, if the API asks, confirm and retry once. */
  stepUp?: boolean;
}

const CSRF_COOKIE_NAME = "noct_csrf_token";

/** Letto dal cookie (non httpOnly per costruzione, pattern double-submit —
 * vedi crates/noct-auth) e riecheggiato come header per le sole
 * richieste autenticate dal cookie di refresh. */
export function readCsrfCookie(): string | null {
  if (typeof document === "undefined") return null;
  const match = document.cookie.match(new RegExp(`(?:^|; )${CSRF_COOKIE_NAME}=([^;]*)`));
  return match ? decodeURIComponent(match[1]) : null;
}

const isStepUpRequired = (err: unknown) =>
  err instanceof ApiClientError && err.status === 403 && err.code === "step_up_required";

async function request<T>(path: string, options: RequestOptions = {}): Promise<T> {
  if (!options.stepUp) return send<T>(path, options);
  const sent = stepUpToken();
  try {
    return await send<T>(path, options, sent);
  } catch (err) {
    if (!isStepUpRequired(err)) throw err;
    // Another call may have confirmed while this one was in flight.
    if (stepUpToken() === sent) dropStepUpToken();
    const fresh = stepUpToken() ?? (await askStepUp());
    if (!fresh) throw err;
    try {
      return await send<T>(path, options, fresh);
    } catch (again) {
      if (isStepUpRequired(again)) dropStepUpToken();
      throw again;
    }
  }
}

async function send<T>(path: string, options: RequestOptions, stepUp?: string | null): Promise<T> {
  const headers: Record<string, string> = {};
  if (stepUp) headers["X-Noct-Step-Up"] = stepUp;
  if (options.token) headers["Authorization"] = `Bearer ${options.token}`;
  if (options.withCredentials) {
    const csrf = readCsrfCookie();
    if (csrf) headers["X-CSRF-Token"] = csrf;
  }

  let body: BodyInit | undefined;
  if (options.formData) {
    body = options.formData;
  } else if (options.body !== undefined) {
    headers["Content-Type"] = "application/json";
    body = JSON.stringify(options.body);
  }

  const res = await fetch(`${apiUrl()}${path}`, {
    method: options.method ?? "GET",
    headers,
    body,
    credentials: options.withCredentials ? "include" : "same-origin",
    signal: options.signal,
    cache: options.cache,
  });

  if (res.status === 204) {
    return undefined as T;
  }

  const contentType = res.headers.get("content-type") ?? "";
  const data: unknown = contentType.includes("application/json") ? await res.json() : undefined;

  if (!res.ok) {
    const message =
      data && typeof data === "object" && "detail" in data
        ? String((data as { detail: unknown }).detail)
        : `Errore ${res.status}`;
    const code = data && typeof data === "object" && "code" in data ? String((data as { code: unknown }).code) : undefined;
    throw new ApiClientError(res.status, message, code);
  }

  return data as T;
}

function withQuery(path: string, params: Record<string, string | undefined>): string {
  const search = new URLSearchParams();
  for (const [key, value] of Object.entries(params)) {
    if (value) search.set(key, value);
  }
  const qs = search.toString();
  return qs ? `${path}?${qs}` : path;
}

/** A settings test needs step-up only when the body carries settings (`{}` tests the saved ones). */
const carriesSettings = (payload: object) => Object.keys(payload).length > 0;

/** Own SMTP of a blog or of the signed-in user: same routes under a different path. */
function tenantSmtp(path: string) {
  return {
    get: (token: string) => request<TenantSmtpSettings>(path, { token }),
    save: (token: string, payload: SmtpSettingsPayload) =>
      request<TenantSmtpSettings>(path, { method: "PUT", token, body: payload }),
    remove: (token: string) => request<void>(path, { method: "DELETE", token }),
    test: (token: string, payload: SmtpSettingsPayload | Record<string, never>) =>
      request<SmtpTestResult>(`${path}/test`, { method: "POST", token, body: payload }),
  };
}

/** Options shared by the content-image upload calls. */
export interface UploadOptions {
  /**
   * Keep the original file. Default false: the backend resizes images larger
   * than 2500 px on the long side and strips metadata. When true, the field
   * `keep_original=true` is sent; otherwise it is omitted.
   */
  keepOriginal?: boolean;
}

/** Multipart body of an identity image: private metadata is removed unless `keepMetadata`. */
function buildIdentityForm(file: File, keepMetadata: boolean): FormData {
  const formData = new FormData();
  formData.append("file", file);
  if (keepMetadata) formData.append("keep_metadata", "true");
  return formData;
}

/** Builds the multipart body of an image upload. */
function buildUploadForm(file: File, options: UploadOptions): FormData {
  const formData = new FormData();
  formData.append("file", file);
  if (options.keepOriginal) formData.append("keep_original", "true");
  return formData;
}

export const api = {
  auth: {
    register: (payload: { username: string; email: string; password: string }) =>
      request<CurrentUser>("/api/v1/auth/register", { method: "POST", body: payload }),
    /** Reader sign-up (solo), step 1: only the email (and captcha); always 202; the code is sent by email. */
    readerSignup: (payload: { email: string; captcha_token?: string }) =>
      request<void>("/api/v1/auth/reader/signup", { method: "POST", body: payload }),
    /** Step 2: the emailed code with the chosen username and password creates the reader account. */
    readerVerify: (payload: { email: string; code: string; username: string; password: string }) =>
      request<CurrentUser>("/api/v1/auth/reader/verify", { method: "POST", body: payload }),
    /** Verifica in tempo reale durante la registrazione, prima di inviare il
     * form: `reason` distingue formato non valido da username già preso. */
    usernameAvailable: (username: string) =>
      request<{ available: boolean; reason: "invalid_format" | "taken" | null }>(
        `/api/v1/auth/username-available?username=${encodeURIComponent(username)}`
      ),
    login: (payload: { email: string; password: string }) =>
      request<LoginResponse>("/api/v1/auth/login", { method: "POST", body: payload, withCredentials: true }),
    verifyMfa: (payload: { challenge: string; code: string }) =>
      request<SessionResponse>("/api/v1/auth/mfa/verify", {
        method: "POST",
        body: payload,
        withCredentials: true,
      }),
    /** Nessun refresh_token da passare: viaggia nel cookie httpOnly, inviato
     * automaticamente dal browser. */
    refresh: () => request<SessionResponse>("/api/v1/auth/refresh", { method: "POST", withCredentials: true }),
    logout: () => request<void>("/api/v1/auth/logout", { method: "POST", withCredentials: true }),
    me: (token: string) => request<CurrentUser>("/api/v1/auth/me", { token }),
    totpSetup: (token: string) =>
      request<{ secret: string; provisioning_uri: string; qr_code_data_uri: string }>(
        "/api/v1/auth/mfa/totp/setup",
        { method: "POST", token, stepUp: true }
      ),
    totpConfirm: (token: string, code: string) =>
      request<void>("/api/v1/auth/mfa/totp/confirm", { method: "POST", token, body: { code }, stepUp: true }),
    emailSetup: (token: string) =>
      request<void>("/api/v1/auth/mfa/email/setup", { method: "POST", token, stepUp: true }),
    emailConfirm: (token: string, code: string) =>
      request<void>("/api/v1/auth/mfa/email/confirm", { method: "POST", token, body: { code }, stepUp: true }),
    /** Senza `code` il backend risponde 202 (`code_required`; con il metodo email spedisce il codice),
     * con un `code` valido 204. */
    disableMfa: (token: string, code?: string) =>
      request<{ code_required: boolean; method: "totp" | "email" } | undefined>("/api/v1/auth/mfa/disable", {
        method: "POST",
        token,
        body: code ? { code } : {},
      }),
    forgotPassword: (payload: { email: string }) =>
      request<void>("/api/v1/auth/password/forgot", { method: "POST", body: payload }),
    resetPassword: (payload: { email: string; code: string; new_password: string }) =>
      request<void>("/api/v1/auth/password/reset", { method: "POST", body: payload }),
  },

  /** Ricerca pubblica nella piattaforma (post, Spazi, utenti): serve al modal del link dell'editor. */
  search: {
    posts: (q: string, limit = 5, signal?: AbortSignal) =>
      request<Post[]>(withQuery("/api/v1/search/posts", { q, limit: String(limit) }), { signal }),
    /** Ricerca tra i post pubblicati di un singolo blog (Space). */
    blogPosts: (slug: string, q: string, limit = 8, signal?: AbortSignal) =>
      request<Post[]>(
        withQuery(`/api/v1/blogs/${encodeURIComponent(slug)}/search`, { q, limit: String(limit) }),
        { signal }
      ),
    blogs: (q: string, limit = 5) => request<PublicBlog[]>(withQuery("/api/v1/blogs", { q, limit: String(limit) })),
    users: (q: string, limit = 5) => request<PublicUser[]>(withQuery("/api/v1/users", { q, limit: String(limit) })),
  },

  graph: {
    /** Mappa dei collegamenti dei propri Spazi (`scope=mine`) o, agli amministratori, di tutta la piattaforma. */
    get: (token: string, params: { scope?: "mine" | "platform"; drafts?: boolean; limit?: number } = {}) =>
      request<GraphData>(
        withQuery("/api/v1/graph", {
          scope: params.scope,
          drafts: params.drafts ? "true" : undefined,
          limit: params.limit ? String(params.limit) : undefined,
        }),
        { token }
      ),
  },

  interests: {
    /** Pubblico, nessun token — elenco di interessi correnti (blocco
     * "interessi utente"): usato dal selettore del profilo e dalla
     * directory utenti, entrambi client component. */
    list: () => request<Interest[]>("/api/v1/interests"),
  },

  blogs: {
    listMine: (token: string) => request<Blog[]>("/api/v1/blogs/mine", { token }),
    /** Blog altrui su cui l'utente ha una membership. */
    memberOf: (token: string) => request<MembershipBlog[]>("/api/v1/blogs/member-of", { token }),
    /** Il token è opzionale ma necessario per i blog `members`/`private`. */
    get: (slug: string, token?: string | null) =>
      request<Blog>(`/api/v1/blogs/${slug}`, { token }),
    create: (
      token: string,
      payload: {
        slug: string;
        title: string;
        default_locale?: string;
        subtitle?: string | null;
        description?: string | null;
        kind?: SpaceKind;
        visibility?: BlogVisibility;
        default_author_display_name?: string | null;
      }
    ) => request<Blog>("/api/v1/blogs", { method: "POST", token, body: payload }),
    update: (
      token: string,
      slug: string,
      payload: {
        is_paused?: boolean;
        extra_locales?: string[];
        comments_auto_close_days?: number | null;
        title?: string;
        /** "" azzera; assente non tocca. */
        subtitle?: string;
        description?: string;
        visibility?: BlogVisibility;
        /** wiki/docs: `wiki` o `docs`; un blog usa sempre `feed`. */
        display_mode?: SpaceDisplayMode;
        comments_mode?: CommentsMode;
        mentions_enabled?: boolean;
        static_pages_enabled?: boolean;
        /** Mappa pubblica su `/{slug}/mappa`. */
        public_map_enabled?: boolean;
        search_indexing_enabled?: boolean;
        ai_crawling_enabled?: boolean;
        /** "" azzera (torna allo username di chi scrive); assente non tocca. */
        default_author_display_name?: string;
      }
    ) => request<Blog>(`/api/v1/blogs/${slug}`, { method: "PATCH", token, body: payload }),
    getConfig: (slug: string, token?: string | null) =>
      request<BlogConfig>(`/api/v1/blogs/${slug}/config`, { token }),
    /** Bibliografia automatica del blog: tutte le note dei post pubblicati. */
    bibliography: (slug: string, token?: string | null) =>
      request<BibliographyEntry[]>(`/api/v1/blogs/${slug}/bibliography`, { token }),
    /** CLAUDE.md #4: come sopra, per i media (immagini) citati nei post pubblicati. */
    mediaBibliography: (slug: string, token?: string | null) =>
      request<MediaBibliographyEntry[]>(`/api/v1/blogs/${slug}/media-bibliography`, { token }),
    /** CLAUDE.md #4: come sopra, per i link citati nei post pubblicati. */
    linksBibliography: (slug: string, token?: string | null) =>
      request<LinkBibliographyEntry[]>(`/api/v1/blogs/${slug}/links-bibliography`, { token }),
    /** Suggerimenti per l'autocomplete delle @menzioni nell'editor. */
    mentionableUsers: (token: string, slug: string, q: string) =>
      request<{ username: string; display_name: string | null; avatar_url: string | null }[]>(
        `/api/v1/blogs/${slug}/mentionable-users?q=${encodeURIComponent(q)}`,
        { token }
      ),
    updateConfig: (token: string, slug: string, config: BlogConfig) =>
      request<BlogConfig>(`/api/v1/blogs/${slug}/config`, { method: "PUT", token, body: config }),
    follow: (token: string, slug: string) =>
      request<void>(`/api/v1/blogs/${slug}/follow`, { method: "POST", token }),
    unfollow: (token: string, slug: string) =>
      request<void>(`/api/v1/blogs/${slug}/follow`, { method: "DELETE", token }),
    followers: (slug: string) => request<{ username: string }[]>(`/api/v1/blogs/${slug}/followers`),
    overview: (token: string, slug: string) => request<BlogOverview>(`/api/v1/blogs/${slug}/overview`, { token }),
    /** B3 (danger zone): trasferimento a un coautore, cancellazione con tolleranza, ripristino. */
    transfer: (token: string, slug: string, username: string) =>
      request<Blog>(`/api/v1/blogs/${slug}/transfer`, { method: "POST", token, body: { username } }),
    softDelete: (token: string, slug: string, confirmSlug: string) =>
      request<Blog>(`/api/v1/blogs/${slug}`, { method: "DELETE", token, body: { confirm_slug: confirmSlug } }),
    restore: (token: string, slug: string) => request<Blog>(`/api/v1/blogs/${slug}/restore`, { method: "POST", token }),
    /** URL dell'export ZIP (solo proprietario): scaricato con fetch + blob, vedi SettingsTab. */
    exportUrl: (slug: string) => `${apiUrl()}/api/v1/blogs/${slug}/export`,
    /** Immagine da incorporare nel contenuto o da usare come cover di un post.
     * `is_sensitive`: risultato della moderazione automatica (nudità/contenuti
     * sensibili) fatta lato backend al momento dell'upload — vedi API.md. */
    uploadMedia: (token: string, slug: string, file: File, options: UploadOptions = {}) => {
      const formData = buildUploadForm(file, options);
      return request<{ url: string; is_sensitive: boolean }>(`/api/v1/blogs/${slug}/media`, {
        method: "POST",
        token,
        formData,
      });
    },
    /** Immagine di copertina del blog (banner della home pubblica, facoltativa):
     * stessa moderazione automatica di uploadMedia. */
    uploadCoverImage: (token: string, slug: string, file: File, options: UploadOptions = {}) => {
      const formData = buildUploadForm(file, options);
      return request<Blog>(`/api/v1/blogs/${slug}/cover-image`, { method: "POST", token, formData });
    },
    /** Avviso manuale sui contenuti della cover già caricata, senza ricaricarla.
     * `altText` assente: non tocca l'alt text attuale. */
    updateCoverImageCategories: (token: string, slug: string, categories: string[], altText?: string) =>
      request<Blog>(`/api/v1/blogs/${slug}/cover-image`, {
        method: "PATCH",
        token,
        body: altText === undefined ? { categories } : { categories, alt_text: altText },
      }),
    /** Formato e punto focale della copertina. Solo le chiavi passate vengono inviate:
     * le altre restano invariate, categorie e flag sensibili compresi. */
    updateCoverImageLayout: (
      token: string,
      slug: string,
      layout: { format?: CoverImageFormat; focus_y?: number }
    ) => request<Blog>(`/api/v1/blogs/${slug}/cover-image`, { method: "PATCH", token, body: layout }),
    deleteCoverImage: (token: string, slug: string) =>
      request<Blog>(`/api/v1/blogs/${slug}/cover-image`, { method: "DELETE", token }),
    /** Favicon dedicata del blog (facoltativa): nessuna moderazione, icona di identità. */
    uploadFavicon: (token: string, slug: string, file: File, keepMetadata = false) =>
      request<Blog>(`/api/v1/blogs/${slug}/favicon`, { method: "POST", token, formData: buildIdentityForm(file, keepMetadata) }),
    deleteFavicon: (token: string, slug: string) =>
      request<Blog>(`/api/v1/blogs/${slug}/favicon`, { method: "DELETE", token }),
    /** B9: pubblicazioni. */
    listPublications: (slug: string, token?: string | null) => request<Publication[]>(`/api/v1/blogs/${slug}/publications`, { token }),
    getPublication: (slug: string, ref: string, token?: string | null) =>
      request<PublicationDetail>(`/api/v1/blogs/${slug}/publications/${ref}`, { token }),
    createPublication: (token: string, slug: string, payload: { name: string; title: string; description?: string | null }) =>
      request<Publication>(`/api/v1/blogs/${slug}/publications`, { method: "POST", token, body: payload }),
    updatePublication: (token: string, slug: string, ref: string, payload: { name?: string; title?: string; description?: string | null }) =>
      request<Publication>(`/api/v1/blogs/${slug}/publications/${ref}`, { method: "PATCH", token, body: payload }),
    deletePublication: (token: string, slug: string, ref: string) =>
      request<void>(`/api/v1/blogs/${slug}/publications/${ref}`, { method: "DELETE", token }),
    orderPublication: (token: string, slug: string, ref: string, postIds: string[]) =>
      request<PublicationDetail>(`/api/v1/blogs/${slug}/publications/${ref}/order`, { method: "PUT", token, body: { post_ids: postIds } }),
    /** B8: libreria note (proprietario e collaboratori). */
    listNotes: (token: string, slug: string, q?: string) => request<BlogNote[]>(withQuery(`/api/v1/blogs/${slug}/notes`, { q }), { token }),
    createNote: (token: string, slug: string, payload: { content: string; kind: NoteKind; url?: string | null }) =>
      request<BlogNote>(`/api/v1/blogs/${slug}/notes`, { method: "POST", token, body: payload }),
    updateNote: (token: string, slug: string, noteId: string, payload: { content?: string; kind?: NoteKind; url?: string | null }) =>
      request<BlogNote>(`/api/v1/blogs/${slug}/notes/${noteId}`, { method: "PATCH", token, body: payload }),
    deleteNote: (token: string, slug: string, noteId: string) => request<void>(`/api/v1/blogs/${slug}/notes/${noteId}`, { method: "DELETE", token }),
    mergeNote: (token: string, slug: string, noteId: string, intoId: string) =>
      request<BlogNote>(`/api/v1/blogs/${slug}/notes/${noteId}/merge`, { method: "POST", token, body: { into_id: intoId } }),
    importNotes: (token: string, slug: string, bibtex: string) =>
      request<BlogNote[]>(`/api/v1/blogs/${slug}/notes/import`, { method: "POST", token, body: { bibtex } }),
    notesExportUrl: (slug: string) => `${apiUrl()}/api/v1/blogs/${slug}/notes/export.bib`,
    /** B7: libreria media (proprietario e collaboratori). */
    mediaLibrary: (token: string, slug: string) => request<MediaLibrary>(`/api/v1/blogs/${slug}/media`, { token }),
    syncMediaLibrary: (token: string, slug: string) => request<MediaLibrary>(`/api/v1/blogs/${slug}/media/sync`, { method: "POST", token }),
    updateMedia: (
      token: string,
      slug: string,
      mediaId: string,
      /** Omitted `tags` leaves the tags unchanged; otherwise they replace the own tags (at most 5). */
      payload: { alt_text?: string; title?: string; caption?: string; categories?: SensitivityCategory[]; tags?: string[] },
    ) => request<MediaFile>(`/api/v1/blogs/${slug}/media/${mediaId}`, { method: "PATCH", token, body: payload }),
    deleteMedia: (token: string, slug: string, mediaId: string) =>
      request<void>(`/api/v1/blogs/${slug}/media/${mediaId}`, { method: "DELETE", token }),
    /** Saves an edited copy of a library image; the source stays unchanged. `use_as_cover` is owner only. */
    editMedia: (token: string, slug: string, mediaId: string, payload: MediaEditPayload) =>
      request<MediaEditResult>(`/api/v1/blogs/${slug}/media/${mediaId}/edit`, { method: "POST", token, body: payload }),
    /** Bulk delete of unused media (1 to 100 ids of one blog). Blocked ids are reported, not failed. */
    deleteUnusedMedia: (token: string, slug: string, ids: string[]) =>
      request<MediaBulkDeleteResult>(`/api/v1/blogs/${slug}/media/delete`, { method: "POST", token, body: { ids } }),
    listCategories: (slug: string) => request<Category[]>(`/api/v1/blogs/${slug}/categories`),
    createCategory: (token: string, slug: string, payload: { name: string; slug: string }) =>
      request<Category>(`/api/v1/blogs/${slug}/categories`, { method: "POST", token, body: payload }),
    updateCategory: (
      token: string,
      slug: string,
      categoryId: string,
      payload: { name?: string; slug?: string }
    ) =>
      request<Category>(`/api/v1/blogs/${slug}/categories/${categoryId}`, {
        method: "PATCH",
        token,
        body: payload,
      }),
    deleteCategory: (token: string, slug: string, categoryId: string) =>
      request<void>(`/api/v1/blogs/${slug}/categories/${categoryId}`, { method: "DELETE", token }),

    // --- Pagine statiche del blog: feature opt-in (Blog.static_pages_enabled) ---
    listPages: (slug: string, locale: string, token?: string | null) =>
      request<Page[]>(`/api/v1/blogs/${slug}/pages?locale=${locale}`, { token }),
    getPage: (slug: string, pageSlug: string, locale: string, token?: string | null) =>
      request<Page>(`/api/v1/blogs/${slug}/pages/${pageSlug}?locale=${locale}`, { token }),
    /** Per l'editor di dashboard: recupera per id (bozza inclusa), non per slug/locale. */
    getPageById: (token: string | null, slug: string, pageId: string) =>
      request<Page>(`/api/v1/blogs/${slug}/pages/by-id/${pageId}`, { token }),
    createPage: (
      token: string,
      slug: string,
      payload: { slug: string; locale: string; title: string; content: string; is_published: boolean }
    ) => request<Page>(`/api/v1/blogs/${slug}/pages`, { method: "POST", token, body: payload }),
    addPageTranslation: (
      token: string,
      slug: string,
      pageId: string,
      payload: { slug: string; locale: string; title: string; content: string; is_published: boolean }
    ) =>
      request<Page>(`/api/v1/blogs/${slug}/pages/${pageId}/translations`, {
        method: "POST",
        token,
        body: payload,
      }),
    pageTranslations: (slug: string, pageId: string) =>
      request<PageTranslationSummary[]>(`/api/v1/blogs/${slug}/pages/${pageId}/translations`),
    updatePage: (
      token: string,
      slug: string,
      pageId: string,
      payload: { slug?: string; title?: string; content?: string; is_published?: boolean }
    ) =>
      request<Page>(`/api/v1/blogs/${slug}/pages/${pageId}`, { method: "PATCH", token, body: payload }),
    deletePage: (token: string, slug: string, pageId: string) =>
      request<void>(`/api/v1/blogs/${slug}/pages/${pageId}`, { method: "DELETE", token }),

    // --- Collaboratori: membership e inviti ---
    members: (token: string, slug: string) =>
      request<BlogMember[]>(`/api/v1/blogs/${slug}/members`, { token }),
    updateMemberRole: (token: string, slug: string, userId: string, role: BlogRole) =>
      request<BlogMember>(`/api/v1/blogs/${slug}/members/${userId}`, {
        method: "PATCH",
        token,
        body: { role },
      }),
    removeMember: (token: string, slug: string, userId: string) =>
      request<void>(`/api/v1/blogs/${slug}/members/${userId}`, { method: "DELETE", token }),
    /** Il collaboratore imposta il proprio alias per questo blog. */
    updateMyMembership: (token: string, slug: string, authorDisplayName: string) =>
      request<MembershipBlog>(`/api/v1/blogs/${slug}/my-membership`, {
        method: "PATCH",
        token,
        body: { author_display_name: authorDisplayName },
      }),
    listInvitations: (token: string, slug: string) =>
      request<BlogInvitation[]>(`/api/v1/blogs/${slug}/invitations`, { token }),
    createInvitation: (token: string, slug: string, username: string, role: BlogRole) =>
      request<BlogInvitation>(`/api/v1/blogs/${slug}/invitations`, {
        method: "POST",
        token,
        body: { username, role },
      }),
    revokeInvitation: (token: string, slug: string, invitationId: string) =>
      request<void>(`/api/v1/blogs/${slug}/invitations/${invitationId}`, {
        method: "DELETE",
        token,
      }),
    /** Inviti a collaborare ricevuti dall'utente corrente, ancora in attesa. */
    receivedInvitations: (token: string) =>
      request<BlogInvitation[]>("/api/v1/blogs/received-invitations", { token }),
    acceptInvitation: (token: string, invitationId: string) =>
      request<BlogInvitation>(`/api/v1/blogs/received-invitations/${invitationId}/accept`, {
        method: "POST",
        token,
      }),
    declineInvitation: (token: string, invitationId: string) =>
      request<BlogInvitation>(`/api/v1/blogs/received-invitations/${invitationId}/decline`, {
        method: "POST",
        token,
      }),
  },

  seo: {
    /** Identità e SEO del portale (Super Admin e amministratori). */
    get: (token: string) => request<SeoAdmin>("/api/v1/admin/seo", { token }),
    /** Sostituisce l'insieme: i campi assenti si azzerano, le lingue non inviate spariscono. */
    save: (
      token: string,
      payload: {
        site_name?: string;
        noindex?: boolean;
        google_verification?: string;
        bing_verification?: string;
        yandex_verification?: string;
        twitter_site?: string;
        theme_color?: string;
        extra_meta?: { name: string; content: string }[];
        locales?: Record<string, Partial<SeoLocaleText>>;
      }
    ) => request<SeoAdmin>("/api/v1/admin/seo", { method: "PUT", token, body: payload }),
    uploadIcon: (token: string, file: File) => {
      const formData = new FormData();
      formData.append("file", file);
      return request<SeoAdmin>("/api/v1/admin/branding/icon", { method: "POST", token, formData });
    },
    deleteIcon: (token: string) => request<SeoAdmin>("/api/v1/admin/branding/icon", { method: "DELETE", token }),
    uploadSocial: (token: string, file: File, keepMetadata = false) =>
      request<SeoAdmin>("/api/v1/admin/branding/social", { method: "POST", token, formData: buildIdentityForm(file, keepMetadata) }),
    deleteSocial: (token: string) => request<SeoAdmin>("/api/v1/admin/branding/social", { method: "DELETE", token }),
  },

  legal: {
    overview: (token: string) => request<LegalOverview>("/api/v1/admin/legal", { token }),
    saveSettings: (token: string, payload: Record<string, string | number | undefined>) =>
      request<LegalOverview>("/api/v1/admin/legal/settings", { method: "PUT", token, body: payload }),
    doc: (token: string, doc: LegalDocKey, locale: string) =>
      request<LegalDoc>(`/api/v1/admin/legal/${doc}/${locale}`, { token }),
    saveDoc: (token: string, doc: LegalDocKey, locale: string, payload: { title: string; content: string }) =>
      request<LegalDoc>(`/api/v1/admin/legal/${doc}/${locale}`, { method: "PUT", token, body: payload }),
    /** `from`: lingua da cui ripartire; assente = il modello della stessa lingua (solo it/en). */
    reset: (token: string, doc: LegalDocKey, locale: string, from?: string) =>
      request<LegalDoc>(`/api/v1/admin/legal/${doc}/${locale}/reset`, { method: "POST", token, body: from ? { from } : {} }),
    publish: (token: string, doc: LegalDocKey, locale: string, replaceExisting = false) =>
      request<LegalDoc>(`/api/v1/admin/legal/${doc}/${locale}/publish`, {
        method: "POST",
        token,
        body: replaceExisting ? { replace_existing: true } : {},
      }),
    unpublish: (token: string, doc: LegalDocKey, locale: string) =>
      request<LegalDoc>(`/api/v1/admin/legal/${doc}/${locale}/unpublish`, { method: "POST", token, body: {} }),
    remove: (token: string, doc: LegalDocKey, locale: string) =>
      request<void>(`/api/v1/admin/legal/${doc}/${locale}`, { method: "DELETE", token }),
  },

  siteTexts: {
    /** Testi sovrascritti per una lingua (solo le chiavi modificate). */
    get: (locale: string) => request<{ locale: string; texts: Record<string, string> }>(`/api/v1/site-texts?locale=${locale}`),
    /** `null` ripristina il testo predefinito di quella chiave. */
    save: (token: string, locale: string, texts: Record<string, string | null>) =>
      request<{ locale: string; texts: Record<string, string> }>(`/api/v1/admin/site-texts/${locale}`, {
        method: "PUT",
        token,
        body: { texts },
      }),
  },
  gitSync: {
    get: (token: string, slug: string) => request<GitSyncStatus>(`/api/v1/blogs/${slug}/git-sync`, { token }),
    /** `secret` (solo https) assente = invariato (obbligatorio alla prima configurazione); con `ssh` la chiave la
     * genera la piattaforma e `host_fingerprint` è l'impronta attesa dell'host. */
    save: (
      token: string,
      slug: string,
      payload: {
        remote_url: string;
        auth_method?: "https" | "ssh";
        branch?: string;
        username?: string;
        secret?: string;
        regenerate_key?: boolean;
        host_fingerprint?: string;
        include_drafts?: boolean;
        enabled?: boolean;
      }
    ) => request<GitSyncStatus>(`/api/v1/blogs/${slug}/git-sync`, { method: "PUT", token, body: payload }),
    remove: (token: string, slug: string) => request<void>(`/api/v1/blogs/${slug}/git-sync`, { method: "DELETE", token }),
    /** Impronte attese delle host key dei provider (Super Admin). */
    knownHosts: {
      list: (token: string) => request<KnownHost[]>("/api/v1/admin/git-sync/known-hosts", { token }),
      save: (
        token: string,
        payload: { host: string; port?: number; fingerprints: string[]; note?: string }
      ) => request<KnownHost>("/api/v1/admin/git-sync/known-hosts", { method: "PUT", token, body: payload }),
      remove: (token: string, host: string, port: number) =>
        request<void>(`/api/v1/admin/git-sync/known-hosts/${encodeURIComponent(host)}/${port}`, { method: "DELETE", token }),
    },
    run: (token: string, slug: string) => request<void>(`/api/v1/blogs/${slug}/git-sync/run`, { method: "POST", token }),
  },
  wiki: {
    outline: (token: string | null, blogSlug: string, locale?: string) =>
      request<OutlineNode[]>(`/api/v1/blogs/${blogSlug}/outline${locale ? `?locale=${locale}` : ""}`, { token }),
    /** Sostituisce l'indice: `items` nell'ordine voluto, con tutti i post dello Spazio. */
    saveOutline: (token: string, blogSlug: string, items: { id: string; parent_id: string | null }[]) =>
      request<OutlineNode[]>(`/api/v1/blogs/${blogSlug}/outline`, { method: "PUT", token, body: { items } }),
    revisions: (token: string, postId: string) => request<RevisionSummary[]>(`/api/v1/posts/${postId}/revisions`, { token }),
    revision: (token: string, postId: string, revision: number) =>
      request<RevisionDetail>(`/api/v1/posts/${postId}/revisions/${revision}`, { token }),
    diff: (token: string, postId: string, revision: number) =>
      request<RevisionDiff>(`/api/v1/posts/${postId}/revisions/${revision}/diff`, { token }),
    backlinks: (token: string | null, postId: string) => request<Backlink[]>(`/api/v1/posts/${postId}/backlinks`, { token }),
  },
  posts: {
    /** Pubblico: solo pubblicati. Con token e accesso in scrittura: anche le bozze. */
    list: (token: string | null, blogSlug: string, locale?: string) =>
      request<Post[]>(`/api/v1/blogs/${blogSlug}/posts${locale ? `?locale=${locale}` : ""}`, { token }),
    get: (token: string | null, postId: string) => request<Post>(`/api/v1/posts/${postId}`, { token }),
    /** Risolve il permalink pubblico /{blogSlug}/{postSlug} (niente UUID nell'URL). */
    getByPermalink: (token: string | null, blogSlug: string, postSlug: string) =>
      request<Post>(`/api/v1/blogs/${blogSlug}/posts/${postSlug}`, { token }),
    create: (
      token: string,
      blogSlug: string,
      payload: {
        slug: string;
        title: string;
        content: string;
        locale?: string;
        cover_image_url?: string | null;
        cover_image_is_sensitive?: boolean;
        cover_image_categories?: SensitivityCategory[];
        cover_image_alt_text?: string;
        tags?: string[];
        category_id?: string | null;
        publication_id?: string | null;
        notes?: PostNote[];
        /** Spazi wiki/docs: pagina padre (assente o null = radice). */
        parent_id?: string | null;
      }
    ) => request<Post>(`/api/v1/blogs/${blogSlug}/posts`, { method: "POST", token, body: payload }),
    update: (
      token: string,
      postId: string,
      payload: {
        title?: string;
        content?: string;
        cover_image_url?: string | null;
        cover_image_is_sensitive?: boolean;
        /** assente: non tocca le categorie; lista (anche []): le sostituisce
         * — indipendente da cover_image_url, a differenza di
         * cover_image_is_sensitive (vedi backend/API.md). */
        cover_image_categories?: SensitivityCategory[];
        /** assente: non tocca; presente (anche null/""): azzera o sostituisce
         * — indipendente da cover_image_url, come cover_image_categories. */
        cover_image_alt_text?: string | null;
        tags?: string[];
        /** assente: non tocca la categoria; null: la rimuove; id: la imposta. */
        category_id?: string | null;
        /** B9: stesso schema di category_id per la pubblicazione. */
        publication_id?: string | null;
        /** assente: non tocca le note; lista (anche []): le sostituisce. */
        notes?: PostNote[];
        /** assente: non tocca; null: torna a ereditare da Blog.comments_mode;
         * valore: imposta un override per questo solo post. */
        comments_mode?: CommentsMode | null;
        /** assente: non tocca; null: torna a ereditare da Blog.search_indexing_enabled/
         * ai_crawling_enabled; valore: imposta un override per questo solo post. */
        search_indexing_enabled?: boolean | null;
        ai_crawling_enabled?: boolean | null;
        /** Spazi wiki/docs: assente non tocca; null: radice; id: sposta sotto quella pagina. */
        parent_id?: string | null;
        /** Spazi wiki/docs: nota che accompagna la revisione creata da questo salvataggio. */
        revision_summary?: string;
      }
    ) => request<Post>(`/api/v1/posts/${postId}`, { method: "PATCH", token, body: payload }),
    /** Pubblica subito, o pianifica se `publishedAt` (ISO) è nel futuro. */
    publish: (token: string, postId: string, publishedAt?: string) =>
      request<Post>(`/api/v1/posts/${postId}/publish`, {
        method: "POST",
        token,
        body: publishedAt ? { published_at: publishedAt } : undefined,
      }),
    /** Conteggio lettura aggregato (B2): pubblico, nessun dato del lettore. */
    recordRead: (postId: string) => request<void>(`/api/v1/posts/${postId}/read`, { method: "POST" }),
    submitForReview: (token: string, postId: string) =>
      request<Post>(`/api/v1/posts/${postId}/submit-for-review`, { method: "POST", token }),
    /** Toglie dalla pubblicazione (anche un post pianificato): torna in bozza. */
    unpublish: (token: string, postId: string) =>
      request<Post>(`/api/v1/posts/${postId}/unpublish`, { method: "POST", token }),
    /** Eliminazione definitiva (commenti, note e frammenti del post compresi). */
    remove: (token: string, postId: string) => request<void>(`/api/v1/posts/${postId}`, { method: "DELETE", token }),
    returnToDraft: (token: string, postId: string) =>
      request<Post>(`/api/v1/posts/${postId}/return-to-draft`, { method: "POST", token }),
    translations: (postId: string) =>
      request<PostTranslationSummary[]>(`/api/v1/posts/${postId}/translations`),
    addTranslation: (
      token: string,
      postId: string,
      payload: {
        slug: string;
        locale: string;
        title: string;
        content: string;
        cover_image_url?: string | null;
        cover_image_categories?: SensitivityCategory[];
        cover_image_alt_text?: string;
        tags?: string[];
        category_id?: string | null;
        notes?: PostNote[];
      }
    ) => request<Post>(`/api/v1/posts/${postId}/translations`, { method: "POST", token, body: payload }),
  },

  comments: {
    listApproved: (postId: string) => request<Comment[]>(`/api/v1/posts/${postId}/comments`),
    listPending: (token: string, postId: string) =>
      request<Comment[]>(`/api/v1/posts/${postId}/comments/pending`, { token }),
    /** Moderazione trasversale: commenti di tutti i post del blog in una sola
     * richiesta (default `pending`), invece di una fetch per post. */
    /** B4: `reported` mostra i segnalati alla piattaforma (qualunque stato). */
    listForBlog: (token: string, blogSlug: string, status: CommentStatus = "pending", reported = false) =>
      request<BlogComment[]>(`/api/v1/blogs/${blogSlug}/comments?status=${status}${reported ? "&reported=true" : ""}`, { token }),
    create: (
      token: string | null,
      postId: string,
      payload: {
        content: string;
        parent_id?: string;
        author_display_name?: string;
        author_email?: string;
        /** Richiesto solo per un commento anonimo su un post/blog con
         * comments_mode "everyone" — token del widget Cloudflare Turnstile. */
        captcha_token?: string;
      }
    ) => request<Comment>(`/api/v1/posts/${postId}/comments`, { method: "POST", token, body: payload }),
    approve: (token: string, commentId: string) =>
      request<Comment>(`/api/v1/comments/${commentId}/approve`, { method: "POST", token }),
    report: (token: string, commentId: string, note: string) =>
      request<Comment>(`/api/v1/comments/${commentId}/report`, { method: "POST", token, body: { note } }),
    blockAuthor: (token: string, commentId: string, note?: string) =>
      request<BlockedAuthor>(`/api/v1/comments/${commentId}/block-author`, { method: "POST", token, body: { note } }),
    listBlocked: (token: string, blogSlug: string) => request<BlockedAuthor[]>(`/api/v1/blogs/${blogSlug}/blocked`, { token }),
    unblock: (token: string, blogSlug: string, blockId: string) =>
      request<void>(`/api/v1/blogs/${blogSlug}/blocked/${blockId}`, { method: "DELETE", token }),
    reject: (token: string, commentId: string) =>
      request<Comment>(`/api/v1/comments/${commentId}/reject`, { method: "POST", token }),
  },

  /** CLAUDE.md #1: anteprima di un link (titolo/descrizione/immagine Open
   * Graph), usata sia dall'editor sia dal rendering pubblico del post per i
   * link salvati come card. Pubblico, nessun token. */
  reports: {
    /** B5: segnalazione di un blog/post ai moderatori (sessione richiesta). */
    reportBlog: (token: string, slug: string, reason: ReportReason, note?: string) =>
      request<{ id: string }>(`/api/v1/blogs/${slug}/report`, { method: "POST", token, body: { reason, note } }),
    reportPost: (token: string, postId: string, reason: ReportReason, note?: string) =>
      request<{ id: string }>(`/api/v1/posts/${postId}/report`, { method: "POST", token, body: { reason, note } }),
  },

  linkPreview: {
    get: (url: string) =>
      request<{ url: string; title: string | null; description: string | null; image: string | null }>(
        `/api/v1/link-preview?url=${encodeURIComponent(url)}`
      ),
  },

  users: {
    profile: (username: string) => request<Profile>(`/api/v1/users/${username}`),
    /** Profilo privato del proprietario (include l'email) — a differenza di
     * `profile()`, mai leggibile su un altro utente. */
    me: (token: string) => request<MeProfile>("/api/v1/users/me", { token }),
    updateMe: (
      token: string,
      payload: {
        ui_locale?: string;
        /** Citabile ovunque come @username; unico, minuscolo (vedi
         * crates/noct-security/src/validate.rs). Assente non tocca. */
        username?: string;
        bio?: string;
        first_name?: string;
        last_name?: string;
        /** "" azzera l'alias globale; assente non tocca. */
        display_name?: string;
        post_author_name_style?: PostAuthorNameStyle;
        country?: string;
        native_language?: string;
        fallback_languages?: string[];
        /** Opt-out dalla directory pubblica (`GET /users`); assente non tocca. */
        directory_listed?: boolean;
        /** Chiavi canoniche (blocco "interessi utente"), al più 5; assente non tocca. */
        interests?: string[];
      }
    ) => request<MeProfile>("/api/v1/users/me", { method: "PATCH", token, body: payload }),
    followStats: (token: string) => request<FollowStats>("/api/v1/users/me/follow-stats", { token }),
    uploadAvatar: (token: string, file: File, keepMetadata = false) =>
      request<{ avatar_url: string | null }>("/api/v1/users/me/avatar", {
        method: "POST",
        token,
        formData: buildIdentityForm(file, keepMetadata),
      }),
    deleteAvatar: (token: string) =>
      request<void>("/api/v1/users/me/avatar", { method: "DELETE", token }),
    addSocialLink: (token: string, payload: { label: string; url: string }) =>
      request<SocialLink>("/api/v1/users/me/social-links", { method: "POST", token, body: payload }),
    deleteSocialLink: (token: string, linkId: string) =>
      request<void>(`/api/v1/users/me/social-links/${linkId}`, { method: "DELETE", token }),
    follow: (token: string, username: string) =>
      request<void>(`/api/v1/users/${username}/follow`, { method: "POST", token }),
    unfollow: (token: string, username: string) =>
      request<void>(`/api/v1/users/${username}/follow`, { method: "DELETE", token }),
    publicBlogs: (username: string) => request<Blog[]>(`/api/v1/users/${username}/blogs`),
    publicPosts: (username: string) => request<Post[]>(`/api/v1/users/${username}/posts`),
    publicComments: (username: string) => request<PublicComment[]>(`/api/v1/users/${username}/comments`),
    followers: (username: string) =>
      request<{ username: string }[]>(`/api/v1/users/${username}/followers`),
    following: (username: string) =>
      request<{ username: string }[]>(`/api/v1/users/${username}/following`),
    /** GDPR Art. 20: istantanea di tutti i dati collegati all'account,
     * struttura libera. */
    exportData: (token: string) => request<Record<string, unknown>>("/api/v1/users/me/export-data", { token }),
    /** GDPR Art. 17: anonimizza l'account (non lo cancella fisicamente — vedi
     * modules/gdpr). Richiede di ridigitare il proprio username. */
    deleteAccount: (token: string, confirmUsername: string) =>
      request<void>("/api/v1/users/me", {
        method: "DELETE",
        token,
        body: { confirm_username: confirmUsername },
      }),
    /** Cambio email, passo 1/3: invia un codice alla casella attuale. */
    requestEmailChange: (token: string, newEmail: string) =>
      request<{ detail: string }>("/api/v1/users/me/email/request", {
        method: "POST",
        token,
        body: { new_email: newEmail },
      }),
    /** Passo 2/3: verifica il codice inviato alla vecchia casella. */
    verifyCurrentEmail: (token: string, code: string) =>
      request<{ detail: string }>("/api/v1/users/me/email/verify-current", {
        method: "POST",
        token,
        body: { code },
      }),
    /** Passo 3/3: verifica il codice inviato alla nuova casella e applica il cambio. */
    verifyNewEmail: (token: string, code: string) =>
      request<MeProfile>("/api/v1/users/me/email/verify-new", {
        method: "POST",
        token,
        body: { code },
      }),
    /** Annulla una richiesta di cambio email pending, a qualunque passo. */
    cancelEmailChange: (token: string) =>
      request<void>("/api/v1/users/me/email/request", { method: "DELETE", token }),
    /** Registra/sostituisce il dominio custom (stato `pending`), ritorna le
     * istruzioni per il record TXT da pubblicare sul DNS. */
    setDomain: (token: string, domain: string) =>
      request<DomainOut>("/api/v1/users/me/domain", { method: "POST", token, body: { domain } }),
    verifyDomain: (token: string) =>
      request<DomainOut>("/api/v1/users/me/domain/verify", { method: "POST", token }),
    deleteDomain: (token: string) =>
      request<void>("/api/v1/users/me/domain", { method: "DELETE", token }),
    /** Cambio password autenticato (richiede la password attuale): invalida
     * ogni sessione già aperta, anche quella corrente — il chiamante deve
     * rifare login subito dopo. */
    changePassword: (token: string, payload: { current_password: string; new_password: string }) =>
      request<{ status: string }>("/api/v1/users/me/password", { method: "POST", token, body: payload }),
    /** Vista aggregata "tutti i miei blog": tutti i post (qualunque stato),
     * dal più recente — generalizza `posts.list` a più blog insieme. */
    myPosts: (token: string) => request<Post[]>("/api/v1/users/me/posts", { token }),
    myMedia: (token: string) => request<MyMediaFile[]>("/api/v1/users/me/media", { token }),
    myPublications: (token: string) => request<MyPublication[]>("/api/v1/users/me/publications", { token }),
    myLinks: (token: string) => request<MyLinkBibliographyEntry[]>("/api/v1/users/me/links", { token }),
    myBibliography: (token: string) => request<MyBibliographyEntry[]>("/api/v1/users/me/bibliography", { token }),
  },

  fragments: {
    /** Frammenti già salvati dall'utente corrente su questo post — per
     * ri-evidenziarli ad ogni lettura. */
    listForPost: (token: string, postId: string) =>
      request<PostFragment[]>(`/api/v1/posts/${postId}/fragments`, { token }),
    create: (token: string, postId: string, text: string, isPublic: boolean = false) =>
      request<PostFragment>(`/api/v1/posts/${postId}/fragments`, {
        method: "POST",
        token,
        body: { text, is_public: isPublic },
      }),
    /** Raccolta unificata di tutti i frammenti salvati dall'utente. */
    listMine: (token: string) => request<FragmentCollectionEntry[]>("/api/v1/users/me/fragments", { token }),
    /** Cambia la visibilità di un frammento già salvato, anche ex-post. */
    setPublic: (token: string, fragmentId: string, isPublic: boolean) =>
      request<PostFragment>(`/api/v1/fragments/${fragmentId}`, {
        method: "PATCH",
        token,
        body: { is_public: isPublic },
      }),
    remove: (token: string, fragmentId: string) =>
      request<void>(`/api/v1/fragments/${fragmentId}`, { method: "DELETE", token }),
  },

  config: {
    get: () => request<InstanceConfig>("/api/v1/config"),
  },

  /** Pagine statiche del sito principale (admin/pagine, riservato ad
   * Amministratore/Super Admin) — non le pagine di un blog (vedi `blogs.pages` sopra). */
  pages: {
    /** Pubblico: solo pubblicate. Con token admin: anche le bozze. Parametro
     * `q` opzionale: filtra per titolo o slug (sottostringa). */
    list: (token: string | null, locale: string, q?: string) =>
      request<Page[]>(withQuery("/api/v1/pages", { locale, q }), { token }),
    create: (
      token: string,
      payload: { slug: string; locale: string; title: string; content: string; is_published: boolean }
    ) => request<Page>("/api/v1/pages", { method: "POST", token, body: payload }),
    addTranslation: (
      token: string,
      pageId: string,
      payload: { slug: string; locale: string; title: string; content: string; is_published: boolean }
    ) => request<Page>(`/api/v1/pages/${pageId}/translations`, { method: "POST", token, body: payload }),
    translations: (pageId: string) =>
      request<PageTranslationSummary[]>(`/api/v1/pages/${pageId}/translations`),
    update: (
      token: string,
      pageId: string,
      payload: Partial<{ slug: string; title: string; content: string; is_published: boolean }>
    ) => request<Page>(`/api/v1/pages/${pageId}`, { method: "PATCH", token, body: payload }),
  },

  feed: {
    /** Post dei blog/utenti seguiti (mockup 1c "Seguiti"): richiede sessione. */
    following: (token: string, limit = 20) =>
      request<Post[]>(`/api/v1/feed/posts?following=true&limit=${limit}`, { token }),
  },

  /** Module `federation`. The routes answer 404 while the module is disabled. The administration routes
   * are for the super admin only. */
  federation: {
    /** Public hub search of a platform (404 on solo). Never cached; results are untrusted remote data. */
    search: (q: string, options: { cursor?: string; signal?: AbortSignal } = {}) =>
      request<FederationSearchPage>(withQuery("/api/v1/federation/search", { q, cursor: options.cursor }), {
        cache: "no-store",
        signal: options.signal,
      }),
    /** Sharing of one space, owner only. */
    spaceSharing: (token: string, slug: string) =>
      request<FederationSpaceSharing>(`/api/v1/blogs/${encodeURIComponent(slug)}/federation`, { token }),
    updateSpaceSharing: (token: string, slug: string, shared: boolean) =>
      request<FederationSpaceSharing>(`/api/v1/blogs/${encodeURIComponent(slug)}/federation`, {
        method: "PUT",
        token,
        body: { shared },
      }),
    /** Directory configuration, registration, copy and entries. 404 `directory_inactive` in solo. */
    directory: (token: string) => request<AdminDirectory>("/api/v1/admin/federation/directory", { token }),
    /** Step-up. Becomes the directory authority from the stored copy (module `directory` must be active). */
    takeoverDirectory: (token: string) =>
      request<DirectoryTakeover>("/api/v1/admin/federation/directory/takeover", { method: "POST", token, stepUp: true }),
    keys: (token: string) => request<FederationKey[]>("/api/v1/admin/federation/keys", { token }),
    /** Creates a pending key. Publish its TXT, then call `activateKey`. */
    rotateKey: (token: string) =>
      request<FederationKey>("/api/v1/admin/federation/keys/rotate", { method: "POST", token, stepUp: true }),
    /** Checks the DNS of the pending key and makes it active. Rate limited to 10 per minute per user. */
    activateKey: (token: string) =>
      request<FederationKey[]>("/api/v1/admin/federation/keys/activate", { method: "POST", token, stepUp: true }),
    /** Irreversible: erases the private key at once. Compromising the active key also discards a pending key. */
    compromiseKey: (token: string, kid: string) =>
      request<FederationKey[]>("/api/v1/admin/federation/keys/compromise", { method: "POST", token, body: { kid }, stepUp: true }),
    settings: (token: string) => request<FederationSettings>("/api/v1/admin/federation/settings", { token }),
    updateSettings: (token: string, payload: { accept_solo_joins: boolean }) =>
      request<FederationSettings>("/api/v1/admin/federation/settings", { method: "PATCH", token, body: payload, stepUp: true }),
    links: (token: string) => request<FederationLink[]>("/api/v1/admin/federation/links", { token }),
    createLink: (token: string, payload: { fqdn: string; mode: FederationMode; message?: string }) =>
      request<FederationLink>("/api/v1/admin/federation/links", { method: "POST", token, body: payload, stepUp: true }),
    acceptLink: (token: string, id: string, mode: FederationMode) =>
      request<FederationLink>(`/api/v1/admin/federation/links/${encodeURIComponent(id)}/accept`, {
        method: "POST",
        token,
        body: { mode },
        stepUp: true,
      }),
    rejectLink: (token: string, id: string) =>
      request<FederationLink>(`/api/v1/admin/federation/links/${encodeURIComponent(id)}/reject`, { method: "POST", token }),
    /** Revokes an active link or cancels an own request. */
    revokeLink: (token: string, id: string) =>
      request<FederationLink>(`/api/v1/admin/federation/links/${encodeURIComponent(id)}/revoke`, { method: "POST", token }),
    /** Irreversible. */
    deleteLink: (token: string, id: string) =>
      request<void>(`/api/v1/admin/federation/links/${encodeURIComponent(id)}`, { method: "DELETE", token, stepUp: true }),
    blocks: (token: string) => request<FederationBlock[]>("/api/v1/admin/federation/blocks", { token }),
    block: (token: string, fqdn: string) =>
      request<FederationBlock>("/api/v1/admin/federation/blocks", { method: "POST", token, body: { fqdn }, stepUp: true }),
    unblock: (token: string, fqdn: string) =>
      request<void>(`/api/v1/admin/federation/blocks/${encodeURIComponent(fqdn)}`, { method: "DELETE", token, stepUp: true }),
    notices: (token: string) => request<FederationNotice[]>("/api/v1/admin/federation/notices", { token }),
    confirmNotice: (token: string, id: string) =>
      request<FederationNotice>(`/api/v1/admin/federation/notices/${encodeURIComponent(id)}/confirm`, {
        method: "POST",
        token,
        stepUp: true,
      }),
    dismissNotice: (token: string, id: string) =>
      request<FederationNotice>(`/api/v1/admin/federation/notices/${encodeURIComponent(id)}/dismiss`, { method: "POST", token }),
  },

  admin: {
    overview: (token: string) => request<AdminOverview>("/api/v1/admin/overview", { token }),
    /** B6: impostazioni di piattaforma (solo super admin) e coda GDPR. */
    getConfig: (token: string) => request<PlatformConfig>("/api/v1/admin/config", { token }),
    updateConfig: (token: string, payload: Partial<Omit<PlatformConfig, "sso_configured" | "reserved_builtin" | "updated_at" | "infrastructure">>) =>
      request<PlatformConfig>("/api/v1/admin/config", { method: "PATCH", token, body: payload, stepUp: true }),
    /** Proves the identity again. 200 with a token, or 202 when an MFA code is needed. */
    stepUp: (token: string, payload: { password: string; code?: string }) =>
      request<StepUpGrant | { code_required: true; method: "totp" | "email" }>("/api/v1/admin/step-up", {
        method: "POST",
        token,
        body: payload,
      }),
    /** Global SMTP saved from the web (super admin only). */
    getSmtpSettings: (token: string) => request<AdminSmtpSettings>("/api/v1/admin/settings/smtp", { token }),
    saveSmtpSettings: (token: string, payload: SmtpSettingsPayload) =>
      request<AdminSmtpSettings>("/api/v1/admin/settings/smtp", { method: "PUT", token, body: payload, stepUp: true }),
    /** Reverts to the environment values. */
    deleteSmtpSettings: (token: string) => request<void>("/api/v1/admin/settings/smtp", { method: "DELETE", token, stepUp: true }),
    /** `{}` tests the saved (or environment) settings; nothing is saved. */
    testSmtpSettings: (token: string, payload: SmtpSettingsPayload | Record<string, never>) =>
      request<SmtpTestResult>("/api/v1/admin/settings/smtp/test", { method: "POST", token, body: payload, stepUp: carriesSettings(payload) }),
    /** Global storage saved from the web (super admin only). */
    getStorageSettings: (token: string) => request<AdminStorageSettings>("/api/v1/admin/settings/storage", { token }),
    saveStorageSettings: (token: string, payload: StorageSettingsPayload) =>
      request<AdminStorageSettings>("/api/v1/admin/settings/storage", { method: "PUT", token, body: payload, stepUp: true }),
    /** Reverts to the environment values. */
    deleteStorageSettings: (token: string) => request<void>("/api/v1/admin/settings/storage", { method: "DELETE", token, stepUp: true }),
    /** `{}` tests the saved (or environment) settings; nothing is saved, missing buckets are created. */
    testStorageSettings: (token: string, payload: StorageSettingsPayload | Record<string, never>) =>
      request<StorageTestResult>("/api/v1/admin/settings/storage/test", { method: "POST", token, body: payload, stepUp: carriesSettings(payload) }),
    /** Turnstile, SSO and backup destination saved from the web (super admin only). */
    getTurnstileSettings: (token: string) => request<AdminTurnstileSettings>("/api/v1/admin/settings/turnstile", { token }),
    saveTurnstileSettings: (token: string, payload: TurnstileSettingsPayload) =>
      request<AdminTurnstileSettings>("/api/v1/admin/settings/turnstile", { method: "PUT", token, body: payload }),
    deleteTurnstileSettings: (token: string) => request<void>("/api/v1/admin/settings/turnstile", { method: "DELETE", token }),
    getSsoSettings: (token: string) => request<AdminSsoSettings>("/api/v1/admin/settings/sso", { token }),
    saveSsoSettings: (token: string, provider: SsoProviderName, payload: SsoProviderPayload) =>
      request<AdminSsoSettings>(`/api/v1/admin/settings/sso/${provider}`, { method: "PUT", token, body: payload, stepUp: true }),
    deleteSsoSettings: (token: string, provider: SsoProviderName) =>
      request<void>(`/api/v1/admin/settings/sso/${provider}`, { method: "DELETE", token, stepUp: true }),
    getBackupSettings: (token: string) => request<AdminBackupSettings>("/api/v1/admin/settings/backup-s3", { token }),
    saveBackupSettings: (token: string, payload: BackupSettingsPayload) =>
      request<AdminBackupSettings>("/api/v1/admin/settings/backup-s3", { method: "PUT", token, body: payload, stepUp: true }),
    deleteBackupSettings: (token: string) => request<void>("/api/v1/admin/settings/backup-s3", { method: "DELETE", token, stepUp: true }),
    /** `{}` tests the saved (or environment) destination; nothing is saved. */
    testBackupSettings: (token: string, payload: BackupSettingsPayload | Record<string, never>) =>
      request<BackupTestResult>("/api/v1/admin/settings/backup-s3/test", { method: "POST", token, body: payload, stepUp: carriesSettings(payload) }),
    listGdpr: (token: string, status?: GdprRequestStatus) => request<GdprRequest[]>(withQuery("/api/v1/admin/gdpr", { status }), { token }),
    createGdpr: (token: string, payload: { username: string; type: GdprRequestType; note: string }) =>
      request<GdprRequest>("/api/v1/admin/gdpr", { method: "POST", token, body: payload }),
    approveGdpr: (token: string, id: string) => request<GdprRequest>(`/api/v1/admin/gdpr/${id}/approve`, { method: "POST", token }),
    rejectGdpr: (token: string, id: string, note: string) =>
      request<GdprRequest>(`/api/v1/admin/gdpr/${id}/reject`, { method: "POST", token, body: { note } }),
    executeGdpr: (token: string, id: string) => request<Record<string, unknown>>(`/api/v1/admin/gdpr/${id}/execute`, { method: "POST", token }),
    listUsers: (token: string, q?: string) =>
      request<AdminUser[]>(withQuery("/api/v1/admin/users", { q }), { token }),
    /** Super Admin only. Without `password` the server generates one and returns it once. */
    createUser: (token: string, payload: { username: string; email: string; password?: string }) =>
      request<CreatedUser>("/api/v1/admin/users", { method: "POST", token, body: payload }),
    updateUser: (
      token: string,
      userId: string,
      payload: Partial<{ platform_role: PlatformRole; is_active: boolean; note: string }>
    ) => request<AdminUser>(`/api/v1/admin/users/${userId}`, { method: "PATCH", token, body: payload, stepUp: true }),
    /** Reset forzoso della password: innesca verso l'utente lo stesso ciclo
     * email di "password dimenticata" — l'admin non imposta una password,
     * solo avvia l'invio. Sempre 202, nessun corpo. */
    resetUserPassword: (token: string, userId: string) =>
      request<void>(`/api/v1/admin/users/${userId}/reset-password`, { method: "POST", token }),
    listBlogs: (token: string, q?: string) =>
      request<AdminBlog[]>(withQuery("/api/v1/admin/blogs", { q }), { token }),
    /** B5: `state` filtra per stato, `reported` = solo con segnalazioni aperte. */
    listBlogsFiltered: (token: string, filters: Partial<{ q: string; visibility: string; state: string }> = {}) =>
      request<AdminBlog[]>(withQuery("/api/v1/admin/blogs", filters), { token }),
    blogReports: (token: string, blogId: string) => request<BlogReports>(`/api/v1/admin/blogs/${blogId}/reports`, { token }),
    blogAction: (token: string, blogId: string, action: BlogAdminAction, note: string) =>
      request<AdminBlog>(`/api/v1/admin/blogs/${blogId}/action`, {
        method: "POST",
        token,
        body: { action, note },
        // Only this action can need step-up (owner who is a Super Admin).
        stepUp: action === "deactivate_owner",
      }),
    /** Platform mode only. Allows short and reserved names; the owner is an email or a username. */
    createBlog: (token: string, payload: AdminBlogCreate) =>
      request<AdminBlog>("/api/v1/admin/blogs", { method: "POST", token, body: payload }),
    updateBlog: (token: string, blogId: string, payload: { is_suspended: boolean; note?: string }) =>
      request<AdminBlog>(`/api/v1/admin/blogs/${blogId}`, { method: "PATCH", token, body: payload }),
    listPosts: (token: string, q?: string) =>
      request<AdminPost[]>(withQuery("/api/v1/admin/posts", { q }), { token }),
    updatePost: (token: string, postId: string, payload: { is_hidden: boolean; note?: string }) =>
      request<AdminPost>(`/api/v1/admin/posts/${postId}`, { method: "PATCH", token, body: payload }),
    listAuditLog: (
      token: string,
      filters: Partial<{
        action: string;
        actor_id: string;
        target_id: string;
        blog_id: string;
        channel: AuditChannel;
        since: string;
        until: string;
        limit: string;
        offset: string;
      }> = {}
    ) => request<AuditLogEntry[]>(withQuery("/api/v1/admin/audit-log", filters), { token }),
    listComments: (token: string, filters: Partial<{ status: CommentStatus; q: string; reported: boolean }> = {}) =>
      request<AdminComment[]>(
        withQuery("/api/v1/admin/comments", { status: filters.status, q: filters.q, reported: filters.reported ? "true" : undefined }),
        { token }
      ),
  },

  tokens: {
    list: (token: string) => request<ApiToken[]>("/api/v1/tokens", { token }),
    create: (token: string, name: string) =>
      request<ApiTokenCreated>("/api/v1/tokens", { method: "POST", token, body: { name } }),
    revoke: (token: string, tokenId: string) =>
      request<void>(`/api/v1/tokens/${tokenId}`, { method: "DELETE", token }),
  },

  newsletter: {
    /** Pubblico, nessuna autenticazione: doppio opt-in. Risposta sempre
     * generica (202 `{status:"ok"}`), anche se l'indirizzo è già iscritto —
     * anti-enumerazione, vedi modules/newsletter. */
    subscribe: (payload: { email: string; blog_slug?: string | null; locale?: string | null }) =>
      request<{ status: string }>("/api/v1/newsletter/subscribe", { method: "POST", body: payload }),
    confirm: (token: string) =>
      request<{ status: "confirmed" | "already_confirmed" | "invalid" }>(
        `/api/v1/newsletter/confirm?token=${encodeURIComponent(token)}`
      ),
    unsubscribe: (payload: { token: string; reason?: string | null }) =>
      request<{ status: string }>("/api/v1/newsletter/unsubscribe", { method: "POST", body: payload }),
    /** Cancellazione GDPR self-service (Art. 17), idempotente, senza login:
     * chi riceve l'email è già identificato dal token firmato del link. */
    unsubscribeAndDelete: (payload: { token: string }) =>
      request<{ status: string }>("/api/v1/newsletter/unsubscribe/delete", { method: "POST", body: payload }),
    blogStats: (token: string, slug: string) =>
      request<NewsletterStats>(`/api/v1/blogs/${slug}/newsletter/stats`, { token }),
    blogCampaigns: (token: string, slug: string) =>
      request<NewsletterCampaign[]>(`/api/v1/blogs/${slug}/newsletter/campaigns`, { token }),
    createBlogCampaign: (
      token: string,
      slug: string,
      payload: { subject: string; body_markdown: string; scheduled_at?: string | null }
    ) =>
      request<NewsletterCampaign>(`/api/v1/blogs/${slug}/newsletter/campaigns`, {
        method: "POST",
        token,
        body: payload,
      }),
    /** Solo mentre `status === "scheduled"` (409 altrimenti, vedi
     * NewsletterCampaignUpdate). */
    updateBlogCampaign: (token: string, slug: string, campaignId: string, payload: NewsletterCampaignUpdate) =>
      request<NewsletterCampaign>(`/api/v1/blogs/${slug}/newsletter/campaigns/${campaignId}`, {
        method: "PATCH",
        token,
        body: payload,
      }),
    cancelBlogCampaign: (token: string, slug: string, campaignId: string) =>
      request<NewsletterCampaign>(`/api/v1/blogs/${slug}/newsletter/campaigns/${campaignId}`, {
        method: "DELETE",
        token,
      }),
    blogSettings: (token: string, slug: string) =>
      request<NewsletterSettings>(`/api/v1/blogs/${slug}/newsletter/settings`, { token }),
    updateBlogSettings: (token: string, slug: string, payload: NewsletterSettingsUpdate) =>
      request<NewsletterSettings>(`/api/v1/blogs/${slug}/newsletter/settings`, {
        method: "PATCH",
        token,
        body: payload,
      }),
    blogSmtp: (slug: string) => tenantSmtp(`/api/v1/blogs/${slug}/newsletter/smtp`),
    mySmtp: tenantSmtp("/api/v1/me/newsletter/smtp"),
    adminStats: (token: string) => request<NewsletterStats>("/api/v1/admin/newsletter/stats", { token }),
    adminCampaigns: (token: string) => request<NewsletterCampaign[]>("/api/v1/admin/newsletter/campaigns", { token }),
    createAdminCampaign: (
      token: string,
      payload: { subject: string; body_markdown: string; scheduled_at?: string | null }
    ) => request<NewsletterCampaign>("/api/v1/admin/newsletter/campaigns", { method: "POST", token, body: payload }),
    updateAdminCampaign: (token: string, campaignId: string, payload: NewsletterCampaignUpdate) =>
      request<NewsletterCampaign>(`/api/v1/admin/newsletter/campaigns/${campaignId}`, {
        method: "PATCH",
        token,
        body: payload,
      }),
    cancelAdminCampaign: (token: string, campaignId: string) =>
      request<NewsletterCampaign>(`/api/v1/admin/newsletter/campaigns/${campaignId}`, {
        method: "DELETE",
        token,
      }),
    adminSettings: (token: string) => request<AdminNewsletterSettings>("/api/v1/admin/newsletter/settings", { token }),
    updateAdminSettings: (token: string, payload: AdminNewsletterSettingsUpdate) =>
      request<AdminNewsletterSettings>("/api/v1/admin/newsletter/settings", {
        method: "PATCH",
        token,
        body: payload,
      }),
  },
};

export type MediaUploadResult = Awaited<ReturnType<typeof api.blogs.uploadMedia>>;

export type MediaUploadOutcome =
  | { file: File; ok: true; media: MediaUploadResult }
  | { file: File; ok: false; error: string };

export interface UploadMediaManyOptions {
  /** Parallel requests in flight. Default 3. */
  concurrency?: number;
  /** Called after each file settles (success, failure or aborted), with the count of settled files. */
  onProgress?: (done: number, total: number) => void;
  /** Aborting stops files not yet started; requests already in flight run to completion. */
  signal?: AbortSignal;
  /** Sent to every upload of the batch, see `UploadOptions.keepOriginal`. Default false. */
  keepOriginal?: boolean;
}

/**
 * Uploads several images to a blog through `api.blogs.uploadMedia`, one request per file.
 *
 * - Throws `RangeError` before any request when `files.length > GALLERY_MAX`
 *   or when `concurrency` is not a positive integer.
 * - The result keeps the input order, whatever the completion order.
 * - A failed file yields `ok: false` with its error message; the others continue.
 * - Files not started after `signal` aborts yield `ok: false` with an aborted message.
 */
export async function uploadMediaMany(
  token: string,
  slug: string,
  files: File[],
  opts: UploadMediaManyOptions = {},
): Promise<MediaUploadOutcome[]> {
  if (files.length > GALLERY_MAX) {
    throw new RangeError(`Too many files: ${files.length} (max ${GALLERY_MAX})`);
  }
  const concurrency = opts.concurrency ?? 3;
  if (!Number.isInteger(concurrency) || concurrency < 1) {
    throw new RangeError(`Invalid concurrency: ${concurrency} (must be a positive integer)`);
  }

  const total = files.length;
  const results: MediaUploadOutcome[] = new Array(total);
  let nextIndex = 0;
  let settled = 0;

  const runOne = async (index: number): Promise<void> => {
    const file = files[index];
    let outcome: MediaUploadOutcome;
    if (opts.signal?.aborted) {
      outcome = { file, ok: false, error: "Caricamento annullato" };
    } else {
      try {
        // Without the option the call keeps its three arguments (the tests check them).
        const media = opts.keepOriginal
          ? await api.blogs.uploadMedia(token, slug, file, { keepOriginal: true })
          : await api.blogs.uploadMedia(token, slug, file);
        outcome = { file, ok: true, media };
      } catch (err) {
        outcome = { file, ok: false, error: err instanceof Error ? err.message : String(err) };
      }
    }
    results[index] = outcome;
    settled += 1;
    opts.onProgress?.(settled, total);
  };

  const worker = async (): Promise<void> => {
    while (nextIndex < total) {
      const index = nextIndex;
      nextIndex += 1;
      await runOne(index);
    }
  };

  await Promise.all(Array.from({ length: Math.min(concurrency, total) }, () => worker()));
  return results;
}
