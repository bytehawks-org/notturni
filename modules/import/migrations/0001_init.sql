-- noct: generato da `noct-ctl migrate generate` — modulo=import versione=1
-- Rivedere prima del commit; non modificare dopo l'applicazione (il checksum è registrato).

-- crea tabella import_jobs
CREATE TABLE "import_jobs" (
    "id" uuid NOT NULL DEFAULT gen_random_uuid(),
    "blog_id" uuid NOT NULL REFERENCES "blogs" ("id") ON DELETE CASCADE,
    "user_id" uuid NOT NULL REFERENCES "users" ("id") ON DELETE CASCADE,
    "format" varchar(16) NOT NULL,
    "filename" varchar(255) NOT NULL DEFAULT '',
    "mapping" jsonb NOT NULL DEFAULT '{}',
    "options" jsonb NOT NULL DEFAULT '{}',
    "source_key" varchar(512),
    "status" varchar(16) NOT NULL DEFAULT 'queued',
    "items_total" integer NOT NULL DEFAULT 0,
    "processed" integer NOT NULL DEFAULT 0,
    "created_count" integer NOT NULL DEFAULT 0,
    "skipped_count" integer NOT NULL DEFAULT 0,
    "failed_count" integer NOT NULL DEFAULT 0,
    "media_imported" integer NOT NULL DEFAULT 0,
    "media_failed" integer NOT NULL DEFAULT 0,
    "media_map" jsonb NOT NULL DEFAULT '{}',
    "errors" jsonb NOT NULL DEFAULT '[]',
    "error" text,
    "started_at" timestamptz,
    "finished_at" timestamptz,
    "created_at" timestamptz NOT NULL DEFAULT now(),
    "updated_at" timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY ("id")
);
CREATE INDEX "ix_import_jobs_blog_id_created_at" ON "import_jobs" ("blog_id", "created_at");
CREATE INDEX "ix_import_jobs_user_id" ON "import_jobs" ("user_id");
