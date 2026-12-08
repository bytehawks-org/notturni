/** Body of `GET /api/gated-post`: a post of a `members` blog, rendered on the server for a signed-in reader. */
export interface GatedPost {
  id: string;
  title: string;
  /** Optional plain-text subtitle, or null. */
  subtitle: string | null;
  author_display_name: string;
  published_at: string | null;
  /** Sanitized HTML (same renderer as the public post page). */
  html: string;
}
