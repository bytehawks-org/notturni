-- noct: generato da `noct-ctl migrate generate` — modulo=posts versione=3
-- Rivedere prima del commit; non modificare dopo l'applicazione (il checksum è registrato).

-- crea enum post_content_kind
CREATE TYPE "post_content_kind" AS ENUM ('article', 'wiki');

-- aggiunge colonna posts.content_kind
ALTER TABLE "posts" ADD COLUMN "content_kind" "post_content_kind" NOT NULL DEFAULT 'article';

-- crea indice ix_posts_blog_id_content_kind
CREATE INDEX "ix_posts_blog_id_content_kind" ON "posts" ("blog_id", "content_kind");

-- backfill (manuale): i contenuti esistenti degli Spazi wiki e docs sono pagine wiki
UPDATE "posts" SET "content_kind" = 'wiki'
WHERE "blog_id" IN (SELECT "id" FROM "blogs" WHERE "kind" <> 'blog');
