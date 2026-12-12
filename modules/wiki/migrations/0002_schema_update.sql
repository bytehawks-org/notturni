-- noct: generato da `noct-ctl migrate generate` — modulo=wiki versione=2
-- Rivedere prima del commit; non modificare dopo l'applicazione (il checksum è registrato).

-- crea tabella doc_versions
CREATE TABLE "doc_versions" (
    "id" uuid NOT NULL DEFAULT gen_random_uuid(),
    "blog_id" uuid NOT NULL REFERENCES "blogs" ("id") ON DELETE CASCADE,
    "slug" varchar(40) NOT NULL,
    "label" varchar(80) NOT NULL,
    "created_by" uuid REFERENCES "users" ("id") ON DELETE SET NULL,
    "created_at" timestamptz NOT NULL DEFAULT now(),
    "updated_at" timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY ("id"),
    CONSTRAINT "uq_doc_version_blog_slug" UNIQUE ("blog_id", "slug")
);
CREATE INDEX "ix_doc_versions_created_by" ON "doc_versions" ("created_by");

-- crea tabella doc_version_pages
CREATE TABLE "doc_version_pages" (
    "id" uuid NOT NULL DEFAULT gen_random_uuid(),
    "version_id" uuid NOT NULL REFERENCES "doc_versions" ("id") ON DELETE CASCADE,
    "post_id" uuid REFERENCES "posts" ("id") ON DELETE SET NULL,
    "group_id" uuid NOT NULL,
    "slug" varchar(255) NOT NULL,
    "locale" varchar(2) NOT NULL,
    "title" varchar(255) NOT NULL,
    "content" text NOT NULL,
    "parent_group_id" uuid,
    "position" integer NOT NULL DEFAULT 0,
    "created_at" timestamptz NOT NULL DEFAULT now(),
    "updated_at" timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY ("id"),
    CONSTRAINT "uq_doc_version_page_slug" UNIQUE ("version_id", "slug", "locale"),
    CONSTRAINT "uq_doc_version_page_group" UNIQUE ("version_id", "group_id", "locale")
);
CREATE INDEX "ix_doc_version_pages_post_id" ON "doc_version_pages" ("post_id");
