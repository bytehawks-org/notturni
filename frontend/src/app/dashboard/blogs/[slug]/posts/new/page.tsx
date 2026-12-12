"use client";

import { useTranslations } from "next-intl";
import Link from "next/link";
import { useRouter, useParams } from "next/navigation";
import { useEffect, useState, type FormEvent } from "react";

import { Alert } from "@/components/ui/Alert";
import { Button } from "@/components/ui/Button";
import { CategorySelect } from "@/components/editor/CategorySelect";
import { CoverImageUpload } from "@/components/editor/CoverImageUpload";
import { CustomFieldsPanel } from "@/components/editor/CustomFieldsPanel";
import { SnippetsPanel } from "@/components/editor/SnippetsPanel";
import { EditorRail } from "@/components/editor/EditorRail";
import {
  NewPostStatusControl,
  PostCommentsModeControl,
  PostCrawlingControl,
  type NewPostStatus,
} from "@/components/editor/PostMetaControls";
import { PageParentSelect } from "@/components/editor/PageParentSelect";
import { PublicationSelect } from "@/components/editor/PublicationSelect";
import { RichTextEditor } from "@/components/editor/RichTextEditorLazy";
import { TagInput } from "@/components/editor/TagInput";
import { ApiClientError, api } from "@/lib/api";
import { useAuth } from "@/lib/auth-context";
import type { SensitivityCategory } from "@/lib/content-media";
import { slugify } from "@/lib/slug";
import type { CommentsMode, CustomFieldValues, PostContentKind, PostNote } from "@/lib/types";
import { ContentKindSelect } from "@/components/editor/ContentKindSelect";
import { hasIntegratedWiki } from "@/lib/space-mode";

const FORM_ID = "new-post-form";

export default function NewPostPage() {
  const params = useParams<{ slug: string }>();
  const router = useRouter();
  const { accessToken, authFetch } = useAuth();
  const t = useTranslations("NewPostPage");
  const tEditor = useTranslations("PostEditorPage");
  const tc = useTranslations("Common");

  const [slug, setSlug] = useState("");
  // While the user does not edit the slug by hand, it stays linked to the title
  // (automatic suggestion). One typed character in the slug field is enough
  // to unlink it, so a manual edit in progress is not overwritten.
  const [slugTouched, setSlugTouched] = useState(false);
  const [title, setTitle] = useState("");
  const [subtitle, setSubtitle] = useState("");
  const [content, setContent] = useState("");
  const [coverImageUrl, setCoverImageUrl] = useState<string | null>(null);
  const [coverImageIsSensitive, setCoverImageIsSensitive] = useState(false);
  const [coverImageCategories, setCoverImageCategories] = useState<SensitivityCategory[]>([]);
  const [coverImageAltText, setCoverImageAltText] = useState("");
  const [tags, setTags] = useState<string[]>([]);
  const [categoryId, setCategoryId] = useState<string | null>(null);
  // null until the panel has loaded the fields of the Space: then the key is left out of the request
  const [customFields, setCustomFields] = useState<CustomFieldValues | null>(null);
  const [publicationId, setPublicationId] = useState<string | null>(null);
  const [notes, setNotes] = useState<PostNote[]>([]);
  const [isWikiSpace, setIsWikiSpace] = useState(false);
  // blog with its integrated wiki: the author chooses article or wiki page (`?content_kind=wiki` from the index)
  const [hasWiki, setHasWiki] = useState(false);
  const [contentKind, setContentKind] = useState<PostContentKind>(() =>
    typeof window !== "undefined" && new URLSearchParams(window.location.search).get("content_kind") === "wiki" ? "wiki" : "article"
  );
  const isPage = isWikiSpace || (hasWiki && contentKind === "wiki");
  const [parentId, setParentId] = useState<string | null>(null);
  const [status, setStatus] = useState<NewPostStatus>("draft");
  const [commentsMode, setCommentsMode] = useState<CommentsMode | null>(null);
  const [searchIndexingEnabled, setSearchIndexingEnabled] = useState<boolean | null>(null);
  const [aiCrawlingEnabled, setAiCrawlingEnabled] = useState<boolean | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [submitting, setSubmitting] = useState(false);

  useEffect(() => {
    api.blogs
      .get(params.slug, accessToken)
      .then((b) => {
        setIsWikiSpace(b.kind !== "blog");
        setHasWiki(hasIntegratedWiki(b));
      })
      .catch(() => undefined);
  }, [params.slug, accessToken]);

  function handleTitleChange(value: string) {
    setTitle(value);
    if (!slugTouched) setSlug(slugify(value));
  }

  async function handleSubmit(event: FormEvent) {
    event.preventDefault();
    setError(null);
    setSubmitting(true);
    try {
      let post = await authFetch((token) =>
        api.posts.create(token, params.slug, {
          slug,
          title,
          // Optional: omitted when empty.
          ...(subtitle ? { subtitle } : {}),
          content,
          cover_image_url: coverImageUrl,
          cover_image_is_sensitive: coverImageIsSensitive,
          cover_image_categories: coverImageCategories,
          cover_image_alt_text: coverImageAltText,
          tags,
          category_id: categoryId,
          ...(customFields ? { custom_fields: customFields } : {}),
          // a wiki page is never a chapter of a publication
          publication_id: isPage ? null : publicationId,
          notes,
          ...(hasWiki ? { content_kind: contentKind } : {}),
          ...(isPage ? { parent_id: parentId } : {}),
        })
      );
      // The metadata below (comments, crawler) is not part of
      // PostCreateRequest. A post is always created as a draft on the backend, so
      // we apply it here with the same PATCH as the editor, right after the
      // creation and before running the chosen status transition, if any.
      if (commentsMode !== null || searchIndexingEnabled !== null || aiCrawlingEnabled !== null) {
        post = await authFetch((token) =>
          api.posts.update(token, post.id, {
            comments_mode: commentsMode,
            search_indexing_enabled: searchIndexingEnabled,
            ai_crawling_enabled: aiCrawlingEnabled,
          })
        );
      }
      if (status === "review") {
        post = await authFetch((token) => api.posts.submitForReview(token, post.id));
      } else if (status === "published") {
        post = await authFetch((token) => api.posts.publish(token, post.id));
      }
      router.push(`/dashboard/blogs/${params.slug}/posts/${post.id}`);
    } catch (err) {
      setError(err instanceof ApiClientError ? err.message : tc("unexpectedError"));
    } finally {
      setSubmitting(false);
    }
  }

  return (
    <div className="mx-auto max-w-[1080px]">
      <div className="mb-6 flex flex-wrap items-center justify-between gap-y-2 border-b border-border pb-4">
        <Link href={`/dashboard/blogs/${params.slug}`} className="text-sm text-muted hover:text-foreground">
          ‹ {params.slug}
        </Link>
        <Button type="submit" form={FORM_ID} disabled={submitting || !content.trim()}>
          {submitting ? tEditor("savingDraftHint") : tEditor("saveDraftHint")}
        </Button>
      </div>

      <div className="grid gap-8 lg:grid-cols-[minmax(0,1fr)_300px]">
        <form id={FORM_ID} onSubmit={handleSubmit} className="mx-auto w-full max-w-[680px]">
          <input
            value={title}
            onChange={(e) => handleTitleChange(e.target.value)}
            placeholder={t("titlePlaceholder")}
            required
            className="mb-3 w-full border-0 bg-transparent font-serif text-3xl font-semibold leading-tight text-foreground placeholder:text-muted/70 focus:outline-none sm:text-[42px]"
          />
          <input
            value={subtitle}
            onChange={(e) => setSubtitle(e.target.value)}
            maxLength={255}
            placeholder={t("subtitlePlaceholder")}
            aria-label={t("subtitleLabel")}
            className="mb-3 w-full border-0 bg-transparent font-serif text-xl italic leading-snug text-muted placeholder:text-muted/70 focus:outline-none sm:text-[24px]"
          />

          <div className="mb-8 flex flex-wrap items-center gap-1 text-sm text-muted">
            <span>{params.slug}/</span>
            <input
              value={slug}
              onChange={(e) => {
                setSlugTouched(true);
                setSlug(e.target.value);
              }}
              placeholder={t("slugPlaceholder")}
              required
              className="border-0 bg-transparent p-0 text-foreground/70 placeholder:text-muted focus:text-foreground focus:outline-none"
              style={{ width: `${Math.max(slug.length, 14) + 1}ch` }}
            />
          </div>

          <div className="mb-8">
            <CoverImageUpload
              value={coverImageUrl}
              isSensitive={coverImageIsSensitive}
              categories={coverImageCategories}
              altText={coverImageAltText}
              onAltTextChange={setCoverImageAltText}
              onChange={(url, sensitive, categories) => {
                setCoverImageUrl(url);
                setCoverImageIsSensitive(sensitive);
                setCoverImageCategories(categories);
              }}
              onUpload={(file) => authFetch((token) => api.blogs.uploadMedia(token, params.slug, file))}
              blogSlug={params.slug}
              authFetch={authFetch}
            />
          </div>

          <RichTextEditor
            value={content}
            onChange={setContent}
            blogSlug={params.slug}
            authFetch={authFetch}
            notes={notes}
            onNotesChange={setNotes}
          />

          {error && (
            <div className="mt-6">
              <Alert kind="error">{error}</Alert>
            </div>
          )}
        </form>

        <EditorRail
          tabs={[
            {
              id: "post",
              label: t("postTab"),
              content: (
                <>
                  <NewPostStatusControl value={status} onChange={setStatus} />
                  <CategorySelect blogSlug={params.slug} value={categoryId} onChange={setCategoryId} />
                  <CustomFieldsPanel blogSlug={params.slug} value={customFields} onChange={setCustomFields} />
                  <SnippetsPanel blogSlug={params.slug} />
                  {hasWiki && <ContentKindSelect value={contentKind} onChange={setContentKind} />}
                  {!isPage && <PublicationSelect blogSlug={params.slug} value={publicationId} onChange={setPublicationId} />}
                  {isPage && <PageParentSelect blogSlug={params.slug} value={parentId} onChange={setParentId} />}
                  <div>
                    <span className="mb-1.5 block text-xs font-semibold uppercase tracking-[.04em] text-muted">
                      {t("tags")}
                    </span>
                    <TagInput value={tags} onChange={setTags} />
                  </div>
                  <PostCommentsModeControl value={commentsMode} onChange={setCommentsMode} />
                  <PostCrawlingControl
                    label={tEditor("searchEngines")}
                    value={searchIndexingEnabled}
                    onChange={setSearchIndexingEnabled}
                  />
                  <PostCrawlingControl label={tEditor("aiCrawlers")} value={aiCrawlingEnabled} onChange={setAiCrawlingEnabled} />
                </>
              ),
            },
          ]}
        />
      </div>
    </div>
  );
}
