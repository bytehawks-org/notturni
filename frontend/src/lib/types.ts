import type { SensitivityCategory } from "./content-media";
import type { CoverImageFormat } from "./cover-image";

export type PlatformRole = "super_admin" | "amministratore" | "moderatore" | "utente";
export type MfaMethod = "totp" | "email";

export interface CurrentUser {
  id: string;
  username: string;
  email: string;
  /** Global public alias chosen by the user. See Profile.display_name. */
  display_name: string | null;
  mfa_enabled: boolean;
  platform_role: PlatformRole;
  /** B6: chosen UI language (null = platform default). */
  ui_locale: string | null;
  /** Reader account (solo): may only use its own profile, comments and reports. */
  is_reader?: boolean;
}

/** What to show as the author name on the user's own posts when the
 * blog does not enforce an alias. */
export type PostAuthorNameStyle = "username" | "full_name" | "display_name" | "verified_domain";

export const POST_AUTHOR_NAME_STYLE_LABELS: Record<PostAuthorNameStyle, string> = {
  username: "Username",
  full_name: "Nome e cognome",
  display_name: "Alias del profilo",
  verified_domain: "Nome utente verificato",
};

export const PLATFORM_ADMIN_ROLES: PlatformRole[] = ["super_admin", "amministratore"];
/** Roles with access to the cross-blog comment moderation panel
 * (ROADMAP.md §1): the platform admins plus the Moderator role. The
 * Moderator does not see the other administration sections. */
export const PLATFORM_MODERATION_ROLES: PlatformRole[] = ["super_admin", "amministratore", "moderatore"];

/** The refresh token is no longer here. It travels only in an httpOnly cookie
 * set by the backend, never readable from
 * JS/localStorage. See ROADMAP.md "Sessione in localStorage". */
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

/** public: everyone; members: authenticated users only; private: the owner's diary only. */
export type BlogVisibility = "public" | "members" | "private";

/** Space type. Fixed at creation. */
export type SpaceKind = "blog" | "wiki" | "docs";

/** Structure of the public pages: chronological feed, wiki (tree + backlinks), or docs (sidebar + index). */
export type SpaceDisplayMode = "feed" | "wiki" | "docs";

export const BLOG_VISIBILITY_LABELS: Record<BlogVisibility, string> = {
  public: "Pubblico",
  members: "Solo iscritti alla piattaforma",
  private: "Privato (diario)",
};

/** User role specific to a blog (CLAUDE.md #1). */
export type BlogRole = "autore" | "co_autore" | "revisore" | "mediatore";

/** Roles that can be assigned when inviting a collaborator. */
export const INVITABLE_BLOG_ROLES: Extract<BlogRole, "co_autore" | "mediatore">[] = [
  "co_autore",
  "mediatore",
];

export const MAX_BLOG_SUBTITLE = 64;
export const MAX_BLOG_DESCRIPTION = 256;

/** Who can comment (CLAUDE.md #1): the blog default, with an optional
 * override per post (see Post.comments_mode/effective_comments_mode). */
export type CommentsMode = "everyone" | "members" | "closed";

export const COMMENTS_MODES: CommentsMode[] = ["everyone", "members", "closed"];

export interface Blog {
  id: string;
  slug: string;
  title: string;
  /** Short subtitle (max 64 characters). */
  subtitle: string | null;
  /** Short description of the blog (max 256 characters). */
  description: string | null;
  kind: SpaceKind;
  display_mode: SpaceDisplayMode;
  /** The Space has wiki pages: always true for wiki and docs, for a blog when its integrated wiki is on. */
  wiki_enabled: boolean;
  visibility: BlogVisibility;
  custom_domain: string | null;
  comments_mode: CommentsMode;
  /** @mentions in the content turned into links (default: true). */
  mentions_enabled: boolean;
  /** Static pages of the blog: opt-in feature, off by default. */
  static_pages_enabled: boolean;
  /** Public link map at `/{slug}/mappa` (opt-in, off by default). */
  public_map_enabled: boolean;
  /** Wiki pages: the revision history is readable by the readers of the published page. */
  public_history_enabled?: boolean;
  /** Public Bibliografia / Media / Link sections of the Space (default: true). */
  public_bibliography_enabled: boolean;
  public_media_enabled: boolean;
  public_links_enabled: boolean;
  /** Opt-in for crawlers, on by default.
   * Excluding the blog also excludes all its posts, regardless of any
   * override in Post.search_indexing_enabled/ai_crawling_enabled. */
  search_indexing_enabled: boolean;
  ai_crawling_enabled: boolean;
  /** Automatic sending of a newsletter notification for every published post.
   * Managed by PATCH .../newsletter/settings. */
  newsletter_auto_notify_enabled: boolean;
  /** Same as above, managed by the same endpoint: sender name and banner
   * shown in the campaign emails (app/workers/newsletter_consumer.py). */
  newsletter_sender_name: string | null;
  newsletter_banner_url: string | null;
  newsletter_banner_alt_text: string;
  default_locale: string;
  /** Primary blog of a solo instance: it cannot be deleted (409 from the backend). Always false outside solo. */
  is_primary: boolean;
  /** Secondary languages of the blog (informational), in addition to default_locale. */
  extra_locales: string[];
  /** B4: comments close automatically N days after publication (null = never). */
  comments_auto_close_days: number | null;
  /** Voluntary pause by the owner: readers see a "paused" page. */
  is_paused: boolean;
  /** Suspension by a platform admin. */
  is_suspended: boolean;
  /** Soft deletion: restorable until the purge (30 days) runs. */
  deleted_at: string | null;
  /** Default public name for the texts written on this blog. See Post.author_display_name. */
  default_author_display_name: string | null;
  /** Banner of the public home (optional): same automatic moderation
   * as the content media. Manual warning, independent of the categories. */
  cover_image_url: string | null;
  cover_image_is_sensitive: boolean;
  cover_image_categories: SensitivityCategory[];
  cover_image_alt_text: string;
  /** Cover format (`panoramic|standard|tall`): aspect ratio on the public site. */
  cover_image_format: CoverImageFormat;
  /** Vertical focal point of the cover, 0..100 (50 = center). */
  cover_image_focus_y: number;
  /** Dedicated favicon of the blog (optional): no moderation, identity icon. */
  favicon_url: string | null;
  /** `null` for anyone who is not the owner (CLAUDE.md #8). It does not
   * link a blog that uses an alias to the id of the real user behind it. */
  owner_id: string | null;
  created_at: string;
}

/** Entry of `GET /blogs` (public directory): the blog plus the card counts. */
export interface PublicBlog extends Blog {
  post_count: number;
  follower_count: number;
  last_published_at: string | null;
}

/** Entry of `GET /users` (public user directory): a subset of
 * `Profile` for the cards, plus the follower count. Same schema as
 * `PublicBlog` for the blog directory. */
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

/** `GET /blogs/{slug}/overview`: counts for the Overview tab. */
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
  /** Aggregated reads per UTC day, last 30 days (empty days at 0). */
  reads_30d: { day: string; reads: number }[];
  reads_total_30d: number;
  /** Bytes on storage (media + backup). `null` if not computable. */
  storage_bytes: number | null;
  /** Limit set by a Super Admin, in MB. `null` = no limit. */
  storage_limit_mb: number | null;
}

export interface MembershipBlog {
  blog: Blog;
  role: BlogRole;
  /** Alias the user signs posts with on this specific blog. */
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
  /** Dark variant (same constraints as the palette), applied in dark theme on the public pages of the blog. */
  palette_dark?: Record<string, string>;
  typography?: Record<string, string>;
  layout?: string;
  /** Home view of the space: list, masonry, stream, featured or index. See `HomeView` in BlogPageShell. */
  home_view?: string;
  /** Full articles shown in the `stream` view (5 or 10). */
  stream_count?: number;
  /** Override for this blog of the platform footer columns 1/2 only
   * (free Markdown). Never column 3 or the bottom bar, which are always platform-only.
   * Missing or empty: inherits the default. */
  footer?: { column1?: string | null; column2?: string | null };
  [key: string]: unknown;
}

/** Same curated lists as `crates/noct-blogs/src/rules.rs` (CLAUDE.md
 * §5 Estetica: headings in serif, body/links in sans-serif). Keep them
 * in sync if either side changes. */
export const SERIF_FONTS = ["Lora", "Merriweather", "Playfair Display", "Source Serif 4", "Crimson Pro"];
export const SANS_SERIF_FONTS = ["Inter", "Nunito Sans", "Work Sans", "Source Sans 3", "Karla"];
/** Monospace font for code blocks (block "syntax highlighting").
 * Same principle as the lists above. It counts as a third font toward the
 * limit of 3 in CLAUDE.md §5 Estetica, together with headings and body. */
export const MONOSPACE_FONTS = ["JetBrains Mono", "Fira Code", "IBM Plex Mono", "Source Code Pro", "Space Mono"];

/** States persisted by the backend (app/models/post.py). "Pianificato" is not a
 * state of its own: it is `published` with `published_at` in the future. See lib/post-status.ts. */
export type PostStatus = "draft" | "pending_review" | "published";

/** Nature of a post: an article of the feed or a page of the Space wiki (`posts.content_kind`). */
export type PostContentKind = "article" | "wiki";

export interface Post {
  id: string;
  blog_id: string;
  author_id: string;
  author_display_name: string;
  /** Author avatar, if set. `null` even if the displayed name is an alias. */
  author_avatar_url: string | null;
  locale: string;
  translation_group_id: string;
  /** `article` (feed, home, RSS, publications) or `wiki` (page of the Space wiki tree). */
  content_kind: PostContentKind;
  title: string;
  /** Optional plain-text subtitle (max 255 characters). */
  subtitle: string | null;
  slug: string;
  content: string;
  cover_image_url: string | null;
  /** Result of the automatic moderation at upload time. See API.md. */
  cover_image_is_sensitive: boolean;
  /** Content warning categories chosen manually in the Bluesky-style modal (CLAUDE.md #3). */
  cover_image_categories: SensitivityCategory[];
  /** Cover alt text (accessibility), independent of any
   * alt text of the same image in the media library. */
  cover_image_alt_text: string;
  /** Single post only. */
  image_metadata?: ImageMetadataMap;
  /** Expanded `[[noct:...]]` tags of the content (`snippets` module); absent with the module off. */
  snippets?: SnippetResult[];
  /** The post has a reading password. */
  password_protected?: boolean;
  /** Protected and not opened for this reader: `content` is "", `subtitle` null, only the manual tags. */
  locked?: boolean;
  status: PostStatus;
  published_at: string | null;
  created_at: string;
  /** Readable permalink /{blog_slug}/{slug}, without UUID. */
  blog_slug: string;
  permalink: string;
  /** If the blog has @mentions enabled, the rendering turns them into links. */
  mentions_enabled: boolean;
  /** Footnotes, sorted by `idx`. Absent if the `notes` module is disabled. */
  notes?: PostNote[];
  /** Only the tags of the dedicated field (to show them again when editing). */
  manual_tags: string[];
  /** Effective set: manual_tags + hashtags in the text. Five at most in total. */
  tags: string[];
  /** Blog taxonomy: at most one per post, unlike tags.
   * Absent if the `taxonomy` module is disabled. */
  category?: Category | null;
  /** Module `custom_fields`: the public fields with a value, in display order.
   * Absent if the module is disabled. */
  custom_fields?: PublicCustomField[];
  /** B9: owning publication (at most one) and explicit chapter position.
   * Absent if the `publications` module is disabled. */
  publication?: { id: string; name: string; title: string } | null;
  chapter_order?: number | null;
  /** Wiki module (wiki/docs Spaces only): parent page, position among siblings, number of revisions. */
  parent_id?: string | null;
  position?: number;
  revisions?: number;
  /** Override of Blog.comments_mode for this post. `null` inherits from the blog.
   * Absent if the `comments` module is disabled. */
  comments_mode?: CommentsMode | null;
  /** comments_mode if set, otherwise the blog's value. Absent if the `comments` module
   * is disabled. In that case there is no comments section. */
  effective_comments_mode?: CommentsMode;
  /** Override of Blog.search_indexing_enabled/ai_crawling_enabled for this
   * post. `null` inherits from the blog. */
  search_indexing_enabled: boolean | null;
  ai_crawling_enabled: boolean | null;
  /** Always set. They already account for the cascade block if the blog
   * itself is excluded. An override of "true" on the post cannot reopen it. */
  effective_search_indexing_enabled: boolean;
  effective_ai_crawling_enabled: boolean;
}

export interface Category {
  id: string;
  name: string;
  slug: string;
}

export type NoteKind = "book" | "article" | "web" | "note";

/** Footnote of a post: inline Markdown text + number (1-based).
 * In the body of the post, the reference is the marker `[idx](#nota-idx)`. */
/** Optional bibliographic fields of a note (modal "Nota" in the editor,
 * behind the toggle "Aggiungi dettagli bibliografici"). Never required, unlike
 * `content`. BibTeX compatible: `kind` → entrytype, `source`
 * → publisher/journal/organization depending on the type, `issued` → year/date.
 * It is a free string, not a date type: not all sources have a year or a
 * full ISO date. */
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

/** Publications (B9, mockup 2d/3g). */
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

/** Blog notes library (B8, mockup 3b). */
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
  // BibTeX compatibility (see StructuredNoteFields). Same optional fields
  // as post notes, not yet editable from NotesTab.tsx.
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

/** CLAUDE.md #4: like BibliographyCitation, but with the publication date
 * instead of the note number. Used by media and links. */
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
  /** Reply to another comment on the same post. `null` for a top-level comment. */
  parent_id: string | null;
  author_id: string | null;
  author_display_name: string;
  /** Avatar of the registered author, if set. `null` for anonymous comments. */
  author_avatar_url: string | null;
  status: CommentStatus;
  content: string;
  created_at: string;
  /** B4: reported to the platform moderators by the owner/moderator. */
  reported_to_platform: boolean;
  report_note: string | null;
}

/** B4: entry in the blocked list of a blog. */
export interface BlockedAuthor {
  id: string;
  label: string;
  is_anonymous: boolean;
  note: string | null;
  created_at: string;
}

/** Blog media library (B7, mockup 3c). */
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
 * does not belong to. The `post_*` fields are null when the reference is not a post. */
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
  /** Earliest published_at of the published posts using the image; null if none. */
  first_used_at: string | null;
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

/** GET /blogs/{slug}/comments: cross-post moderation in the dashboard.
 * Comments of all posts of the blog, each with the title/slug of its post. */
export interface BlogComment extends Comment {
  post_title: string;
  post_slug: string;
}

/** Owner only (GET /users/me/follow-stats, CLAUDE.md #8):
 * The only place where the real identity and the blog aliases appear together,
 * to know how many people follow the owner in total, under any identity. */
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
  /** `null` = main site page. Set = page of a blog. */
  blog_id: string | null;
  slug: string;
  locale: string;
  translation_group_id: string;
  title: string;
  content: string;
  is_published: boolean;
  created_at: string;
  /** Public permalink: `/p/{slug}` (platform) or `/{blog_slug}/pagina/{slug}` (blog). */
  permalink: string | null;
  /** Mirror of Blog.mentions_enabled (always true for platform pages). */
  mentions_enabled: boolean;
  /** Single page only. */
  image_metadata?: ImageMetadataMap;
  /** Single page, `snippets` module on: expanded `[[noct:...]]` tags of the content. */
  snippets?: SnippetResult[];
}

export interface SocialLink {
  id: string;
  /** Platform key (see lib/social-platforms.tsx), no longer a free label. */
  label: string;
  url: string;
  position: number;
}

/** Profile verification badge (Bluesky/Instagram/Twitter style).
 * CLAUDE.md #5: "none" if never assigned. Only "bronze" has real logic today
 * that assigns it (custom domain verified via DNS). silver/gold/blue
 * are reserved for future integrations. */
export type VerificationTier = "none" | "bronze" | "silver" | "gold" | "blue";

export interface Profile {
  username: string;
  bio: string | null;
  first_name: string | null;
  last_name: string | null;
  /** Global public alias, alternative to username / first and last name. */
  display_name: string | null;
  /** What to show as the author name on the user's posts (if the blog does not enforce an alias). */
  post_author_name_style: PostAuthorNameStyle;
  country: string | null;
  native_language: string | null;
  fallback_languages: string[];
  /** Canonical keys (block "user interests"), at most 5. Resolve
   * the label in the current language through `GET /api/v1/interests`. */
  interests: string[];
  avatar_url: string | null;
  social_links: SocialLink[];
  created_at: string;
  verification_tier: VerificationTier;
  /** Custom domain, present only if verified successfully. */
  custom_domain: string | null;
  /** Fediverse ID placeholder (CLAUDE.md #5): computed, not federated. */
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

/** Private profile of the owner (`GET /users/me`). Unlike
 * `Profile` (public, `GET /users/{username}`), it includes the email and the
 * ongoing cooldown/verification state, which are never exposed to other users. */
export interface MeProfile extends Profile {
  email: string;
  username_changed_at: string | null;
  next_username_change_allowed_at: string | null;
  pending_email_change: PendingEmailChange | null;
  domain_pending_verification: string | null;
  domain_status: CustomDomainStatus | null;
  domain_verification_instructions: DomainVerificationInstructions | null;
  /** Opt-out from the public user directory (`GET /users`). Listed by default. */
  directory_listed: boolean;
  /** Hides the followers/following lists from other users (`PATCH /users/me/follow-lists`). Default false. */
  follow_lists_private: boolean;
}

/** Response of `PATCH /users/me/follow-lists`. */
export interface FollowListsOut {
  follow_lists_private: boolean;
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
  /** Blogs owned. */
  blogs_count: number;
  /** Last use of a refresh session. `null` if never used. */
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

/** `GET /users/{username}/comments`: approved comments signed with the username. */
export interface PublicComment {
  id: string;
  content: string;
  created_at: string;
  post_title: string;
  permalink: string;
}

/** Platform list (dashboard/blog, reserved to Administrator/Super
 * Admin). It differs from `Blog`, which includes all the management fields of
 * the blog that are not needed here. */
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

/** Reader report (B5), as seen from the admin panel. */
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

/** Platform list (admin/moderazione, reserved to Administrator/Super Admin).
 * Unlike `Post`, it includes all three possible states (`PostStatus` above
 * defines only two, for the current use in the other parts of the app). It
 * includes only the fields useful for moderation, not the full content of the post. */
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

/** GET /admin/comments (admin/moderazione-commenti, ROADMAP.md §1).
 * Like `BlogComment`, but across all blogs of the platform. Reserved to
 * Administrator/Super Admin/Moderator, not only to the owner/moderator
 * of a single blog. */
export interface AdminComment extends BlogComment {
  blog_id: string;
  blog_slug: string;
  blog_title: string;
  reported_at: string | null;
}

export type AuditActorType = "user" | "core_token" | "user_token" | "system" | "anonymous";
/** Channel the action came from, computed server-side from `actor_type`
 *. */
export type AuditChannel = "web" | "api" | "system";

/** `GET /api/v1/admin/audit-log` (admin/registro). Append-only log
 * of sensitive actions. Only the events still in the database are listed. Events
 * beyond the retention period are archived on storage. */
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

/** Known actions of the audit log (`crates/noct-audit` and its
 * callers). Only the identifiers are here. The label is in
 * `messages/{it,en}.json` → `AdminAuditLog.action.<entity>.<event>`
 * (nested path lookup from the same point as the id). An action
 * not listed here (or without a translated label) is shown in full.
 * See `admin/registro/page.tsx::actionLabel`. */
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

/** `/api/v1/tokens` (dashboard/token). It never includes the plain value or
 * the hash. The plain value arrives only once, in the creation response (`token`). */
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

/** `GET /api/v1/config`, public. It tells whether to hide the multi-user
 * sections (admin/utenti) in "solo" mode, without needing a session first. */
export interface InstanceConfig {
  deployment_mode: "solo" | "platform";
  /** Public Cloudflare Turnstile site key (never the secret key). `null`
   * if the instance has no captcha configured. In that case, the comments
   * open to everyone cannot be selected (see CommentsMode). */
  turnstile_site_key: string | null;
  /** Active experimental features (`wiki`, `docs`). They decide which Space types can be created. */
  experimental_features: string[];
  /** B6: public values of platform_config. */
  default_locale: string;
  registration_mode: "open" | "invite" | "closed";
  sso_providers: string[];
  /** Slug of the primary blog (solo, `NOCT_DEPLOYMENT_MODE=solo`). Its post pages live at `/post/{slug}`. `null` if not set or in platform mode. */
  primary_blog_slug: string | null;
  /** Solo only: true when reader sign-up is on and SMTP and a captcha secret are set. */
  reader_signup_enabled?: boolean;
  /** Active optional modules: the UI hides the menus, tabs and blocks of the others. */
  modules?: string[];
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
  /** Days the audit events (IP addresses, user agents) stay in the database (default 35). */
  audit_retention_days: number;
  /** Days the weekly audit archives stay on storage before deletion (default 365, never fewer than
   * `audit_retention_days`). */
  audit_archive_retention_days: number;
  /** The value is set by `NOCT_AUDIT_RETENTION_DAYS` / `NOCT_AUDIT_ARCHIVE_RETENTION_DAYS`: read-only. */
  audit_retention_from_env?: boolean;
  audit_archive_retention_from_env?: boolean;
  /** Footer shown on every public page, of the platform and of each blog
   * (free Markdown, images and links included). Columns 1/2 are the default,
   * and each blog can override them in BlogConfig.footer. Column 3 and the
   * bottom bar are always platform-only. `null` = empty. */
  footer_column1_markdown: string | null;
  footer_column2_markdown: string | null;
  footer_column3_markdown: string | null;
  footer_bottom_bar_markdown: string | null;
  /** Full list (replaces, does not add). See `Interest` below. */
  interests: Interest[];
  /** Maximum space per blog (media + backup), in MB. `null` = no limit. */
  max_blog_storage_mb: number | null;
  /** Emails/usernames that assign the GOLD badge (supporters). */
  verification_gold_identifiers: string[];
  /** Emails/usernames/domains that assign the SILVER badge (verified by hand). */
  verification_silver_identifiers: string[];
  /** Email domains that assign the BLUE badge, in addition to the platform's own. */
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

/** Entry of `GET /api/v1/interests` (block "user interests"): a fixed multilingual tag.
 * It has a non-linguistic canonical key and one label per language.
 * The frontend resolves the current language itself (falls back to `key`). */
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

/** Portion of text highlighted and saved by a reader on a published post.
 * Unified collection in /dashboard/frammenti. It never exceeds
 * 15% of the post text (enforced on the client at selection, rechecked
 * on the server). */
export interface PostFragment {
  id: string;
  post_id: string;
  text: string;
  created_at: string;
}

export const MAX_FRAGMENT_RATIO = 0.15;

export interface FragmentCollectionEntry {
  id: string;
  text: string;
  created_at: string;
  post_title: string;
  author_display_name: string;
  /** Public permalink /{blog}/{slug} of the source post. */
  permalink: string;
}

/** Aggregate views "all my blogs" (modules/fragments,
 * dedicated section at the end of the file). Same shape as the per-blog
 * equivalents, with the owning blog attributed on each row (`blog_slug`/
 * `blog_title`). Author view, never filtered by public visibility. */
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
  /** Earliest published_at of the published posts using the image; null if none. */
  first_used_at: string | null;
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

/** Newsletter/mailing list: public double opt-in subscription
 * for a blog (`blog_id` set) or for the platform digest (`blog_id` null). */
export type NewsletterCampaignKind = "post_notification" | "manual";

/** `scheduled` does not imply an automatic send. No scheduler exists yet
 * on the backend. This stays so until a manual send or a future
 * worker arrives. Do not present it in the UI as "will be sent on...". */
export type NewsletterCampaignStatus = "draft" | "scheduled" | "sending" | "sent" | "canceled" | "failed";

export interface NewsletterStats {
  pending: number;
  confirmed: number;
  unsubscribed: number;
}

/** Campaign settings: sender name and banner shown in the HTML email,
 * in addition to the automatic per-blog notice. PATCH is tri-state: an omitted field
 * leaves the value unchanged, and `null` clears it explicitly. */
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

/** Like NewsletterSettings, for the platform digest (blog_id=None).
 * It has no newsletter_auto_notify_enabled. */
export interface AdminNewsletterSettings {
  /** Blogs and users can save their own SMTP (platform; only a super admin can change it). */
  custom_smtp_allowed: boolean;
  /** Blog and personal SMTP may use no encryption (only a super admin can change it). */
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

/** Editable and cancellable only while `status === "scheduled"` (backend
 * app/api/v1/newsletter.py::_require_editable_campaign). Tri-state only on
 * `scheduled_at`: omitted leaves it unchanged. `null` or a past time turns the
 * campaign into an immediate send. */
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

/** A page in the index of a wiki/docs Space, in reading order (`depth` from 0). */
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
  /** Translation group: one node per group. The node shows the translation in the requested language when it
   * exists, otherwise the main language of the Space. */
  group_id?: string;
  translations?: OutlineTranslation[];
}

export interface OutlineTranslation {
  id: string;
  slug: string;
  title: string;
  locale: string;
  status: PostStatus;
  is_visible: boolean;
}

/** A version of the documentation: read-only snapshot of the published pages (`/{space}/versioni/{slug}`). */
export interface DocVersion {
  slug: string;
  label: string;
  pages: number;
  created_at: string;
  updated_at: string;
}

export interface DocVersionPage {
  id: string;
  version: string;
  version_label: string;
  slug: string;
  locale: string;
  title: string;
  content: string;
  translations: { id: string; slug: string; title: string; locale: string }[];
  updated_at: string;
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

/** Git sync of a Space (`GET /blogs/{slug}/git-sync`). The token is never returned. */
export interface GitSyncStatus {
  configured: boolean;
  remote_url: string | null;
  branch: string | null;
  username: string | null;
  auth_method: "https" | "ssh" | null;
  has_secret: boolean;
  /** `ssh` only: deploy key to register with the provider, with write permission. */
  ssh_public_key: string | null;
  /** `ssh` only: SHA256 fingerprints of the host key pinned in the configuration. */
  ssh_host_fingerprints: string[];
  include_drafts: boolean;
  enabled: boolean;
  last_status: "running" | "ok" | "unchanged" | "error" | null;
  last_run_at: string | null;
  last_error: string | null;
  last_commit: string | null;
  last_pages: number | null;
}

/** SSH hosts whose expected fingerprints the platform knows (`GET /admin/git-sync/known-hosts`). */
export interface KnownHost {
  host: string;
  port: number;
  fingerprints: string[];
  note: string | null;
  updated_at: string;
}

/** Node of the link map (`GET /graph`). Extra fields depend on the type. */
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
  /** `in`: post → Spazio · `tag` · `image_tag` (tag of an image the post uses) · `category` · `link`: post → post */
  type: "in" | "tag" | "image_tag" | "category" | "link";
  /** `link` only: `url` (link in the text) or `wiki` (`[[pagina]]`) */
  via?: "url" | "wiki";
}

export interface GraphData {
  /** `space`: the public map of a single Space (`GET /blogs/{slug}/graph`). */
  scope: "mine" | "platform" | "space";
  nodes: GraphNode[];
  edges: GraphEdge[];
  truncated: boolean;
}

export type LegalDocKey = "privacy" | "cookie";

/** A legal document in one language, as listed by `GET /admin/legal`. */
export interface LegalDocSummary {
  doc: LegalDocKey;
  locale: string;
  title: string;
  customized: boolean;
  published: boolean;
  /** text, data or active functions changed after the last publication */
  stale: boolean;
  /** variables used but empty: they block the publication */
  missing: string[];
  /** template errors (unknown variable or condition, unclosed blocks) */
  issues: string[];
  has_template: boolean;
  published_at: string | null;
  updated_at: string;
}

export interface LegalDoc extends LegalDocSummary {
  /** source: Markdown with `{{variables}}` and `{{#if function}}` */
  content: string;
  /** resolved text, the one that is published */
  rendered: string;
  default_content: string | null;
}

export interface LegalOverview {
  /** controller data already entered (empty fields do not appear; `minimum_age` is a number in text) */
  settings: Record<string, string>;
  /** values derived from the installation */
  values: Record<string, string>;
  /** active functions detected */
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

/** `GET /seo/site`: portal identity and meta tags in the requested language (or the best available one). */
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
    /** side (px) → PNG URL */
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

/** Source format of an import (module `import`). */
export type ImportFormat = "wordpress" | "ghost" | "drupal" | "joomla" | "csv" | "json" | "xml";

/** Options of an import, sent as JSON text. Absent keys use the defaults of the backend. */
export interface ImportOptions {
  status?: "keep" | "draft";
  on_conflict?: "skip" | "rename";
  import_media?: boolean;
  include_pages?: boolean;
  base_url?: string;
  content_format?: "html" | "markdown" | "text";
  records?: string;
}

/** Field mapping: target field → source field(s) (the first non-empty one wins; `content` joins them). */
export type ImportMapping = Record<string, string | string[]>;

/** One converted item of the preview; with `error` it cannot be imported. */
export interface ImportPreviewItem {
  error?: string | null;
  title: string;
  slug: string | null;
  status: string;
  published_at: string | null;
  tags: string[];
  category: string | null;
  cover_image: string | null;
  excerpt: string;
}

export interface ImportPreview {
  format: ImportFormat;
  total: number;
  fields: string[];
  /** `null` for a generic file previewed without a mapping (only `total` and `fields`). */
  mapping: ImportMapping | null;
  items: ImportPreviewItem[];
  warnings: string[];
}

export interface ImportJob {
  id: string;
  format: ImportFormat;
  filename: string;
  status: "queued" | "running" | "done" | "failed";
  items_total: number;
  processed: number;
  created_count: number;
  skipped_count: number;
  failed_count: number;
  media_imported: number;
  media_failed: number;
  errors: { index: number; title: string; error: string }[];
  error: string | null;
  mapping: ImportMapping;
  options: ImportOptions;
  created_at: string;
  started_at: string | null;
  finished_at: string | null;
}

/** Options of an export (module `export`). */
export interface ExportInput {
  format: ImportFormat;
  /** Generic formats only (csv, json, xml); the others always carry HTML. */
  content_format?: "markdown" | "html";
  include_drafts?: boolean;
  include_media?: boolean;
}

/** One page of a public archive (`GET /blogs/{slug}/{bibliography|media-bibliography|links-bibliography}/page`):
 * searched, filtered and paginated on the server. */
export interface ArchiveResult<T> {
  items: T[];
  /** Entries after the filters. */
  total: number;
  /** Effective page, clamped to the valid range. */
  page: number;
  page_count: number;
  page_size: number;
  offset: number;
  /** Years with at least one citation, newest first. */
  years: number[];
  /** Bibliography only: the types present in the whole bibliography. */
  kinds?: string[];
  /** Bibliography only: entries per type, entries and distinct citing posts of the whole bibliography. */
  kind_counts?: Record<string, number>;
  all_total?: number;
  post_count?: number;
  /** Links only: distinct sites among the entries after the filters. */
  hosts?: number;
}

/** A module compiled in the binary (`GET /admin/modules`). */
export interface ModuleInfo {
  name: string;
  version: string;
  kind: "core" | "optional";
  description: string;
  requires: string[];
  default_enabled: boolean;
  /** Wanted by the administrator. */
  enabled: boolean;
  /** Running in this replica (the others converge within seconds). */
  active: boolean;
  pending: boolean;
  error: string | null;
  /** Active modules that depend on this one. */
  required_by: string[];
  /** In solo, the mode switches it off anyway. */
  off_in_solo: boolean;
  /** Fixed by the server configuration (NOCT_MODULES_ENABLED / NOCT_MODULES_DISABLED): not editable here. */
  locked: boolean;
}

export type CustomFieldType = "text" | "textarea" | "number" | "date" | "url" | "boolean" | "select";

export interface CustomField {
  id: string;
  key: string;
  label: string;
  field_type: CustomFieldType;
  /** Choices of a `select` field. */
  options: string[];
  help: string;
  /** Shown to the readers; otherwise only to who writes in the Space. */
  public: boolean;
  position: number;
  created_at: string;
  updated_at: string;
}

export interface CustomFieldInput {
  key: string;
  label: string;
  field_type: CustomFieldType;
  options?: string[];
  help?: string;
  public?: boolean;
  position?: number;
}

export type CustomFieldValue = string | number | boolean;
export type CustomFieldValues = Record<string, CustomFieldValue | null>;

export interface PublicCustomField {
  key: string;
  label: string;
  field_type: CustomFieldType;
  value: CustomFieldValue;
}

export interface ExportJob {
  id: string;
  format: ImportFormat;
  status: "queued" | "running" | "done" | "failed" | "expired";
  options: { content_format: "markdown" | "html"; include_drafts: boolean; include_media: boolean };
  items_count: number;
  media_count: number;
  media_skipped: number;
  file_size: number;
  downloadable: boolean;
  error: string | null;
  created_at: string;
  started_at: string | null;
  finished_at: string | null;
  expires_at: string | null;
}

/** Result of one `[[noct:...]]` tag, expanded by the backend (`snippets` module). */
export interface SnippetResult {
  /** Canonical tag, without the Markdown escapes: the text a reader would see. */
  tag: string;
  name: string;
  /** Sanitized HTML (empty on error). */
  html: string;
  text: string;
  /** `unknown` | `args_invalid` | `render_failed` | `too_large` | `too_many`; null when it worked. */
  error: string | null;
}

export interface SnippetParam {
  name: string;
  description: string;
  default: string | null;
  required: boolean;
}

/** Definition of a snippet: base (compiled in), platform (administrators) or Space (owner). */
export interface SnippetDef {
  id: string;
  scope: "base" | "platform" | "space";
  name: string;
  description: string;
  params: SnippetParam[];
  template_html: string;
  template_text: string;
  created_at: string | null;
  updated_at: string | null;
}

export interface SnippetCatalog {
  base: SnippetDef[];
  platform: SnippetDef[];
  space: SnippetDef[] | null;
}

export interface SnippetInput {
  name: string;
  description?: string;
  params?: SnippetParam[];
  template_html: string;
  template_text?: string;
}

export interface SnippetPreviewInput {
  content: string;
  /** Unsaved definition, used in place of the saved one with the same name. */
  draft?: Pick<SnippetInput, "name" | "params" | "template_html" | "template_text">;
}

/** Who owns a layout: a Space (its owner) or the platform (administrators). */
export type LayoutOwner = "space" | "platform";

/** One block of a layout (visual builder). The keys besides `id` and `type` depend on the type:
 * see `lib/layout.ts` (`BLOCK_TYPES`) and the validation in `modules/layouts/src/model.rs`. */
export interface LayoutBlock {
  id: string;
  type: string;
  title?: string;
  markdown?: string;
  view?: string;
  limit?: number;
  tag?: string;
  category?: string;
  locale?: string;
  filterable?: boolean;
  url?: string;
  alt?: string;
  caption?: string;
  link?: string;
  label?: string;
  style?: "primary" | "secondary";
  cover?: boolean;
  columns?: LayoutBlock[][];
}

/** A page layout: blocks of the main column and of the side column (empty = full width). */
export interface PageLayout {
  main: LayoutBlock[];
  aside: LayoutBlock[];
}

/** `GET .../layouts/{page}`: `layout` is null when the page uses the default layout. */
export interface LayoutResponse {
  page: string;
  layout: PageLayout | null;
  /** Expanded `[[noct:...]]` tags of the `text` blocks (`snippets` module on). */
  snippets: SnippetResult[];
  updated_at: string | null;
}

/** `POST .../layouts/{page}/preview`: a draft stored for 10 minutes under `token`. For the
 * `newsletter` page `html` and `text` are the email around a sample body. */
export interface LayoutPreview {
  token: string;
  expires_in: number;
  html: string | null;
  text: string | null;
}

/** `GET /layouts/previews/{token}`: the draft of a preview; `blog` is the Space slug (null = platform). */
export interface LayoutDraft {
  page: string;
  blog: string | null;
  layout: PageLayout;
  snippets: SnippetResult[];
}

/** `GET /domains`: an active personal domain (verified, public Space) and its Space. */
export interface DomainMapping {
  domain: string;
  slug: string;
}

export type BlogDomainStatus = "pending" | "verified" | "failed";

/** `GET|PUT /blogs/{slug}/domain`, `POST /blogs/{slug}/domain/verify`: personal domain of a Space (owner only). */
export interface BlogDomain {
  domain: string;
  status: BlogDomainStatus;
  /** TXT record to publish: `_notturni-challenge.{domain}` = `notturni-verify={token}`. */
  txt_record_name: string;
  txt_record_value: string;
  /** Name to point the domain to with a CNAME (`{slug}.{host}`, or `{host}` without subdomains). */
  cname_target: string;
  /** Verified and the Space is public: only then the domain serves the Space. */
  active: boolean;
  verified_at: string | null;
  /** Apex domain (`example.com`): DNS allows no CNAME there, the A/AAAA records are used instead. */
  apex: boolean;
  /** Ingress addresses for the A/AAAA records (empty when the instance does not publish them). */
  a_records: string[];
  aaaa_records: string[];
}

/** `GET /admin/blog-domains`: personal domains of every Space (platform staff). */
export interface AdminBlogDomain {
  id: string;
  domain: string;
  status: BlogDomainStatus;
  active: boolean;
  blog_slug: string;
  blog_title: string;
  owner_username: string;
  verified_at: string | null;
  created_at: string;
}
