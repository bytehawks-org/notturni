-- noct: generato da `noct-ctl migrate generate` — modulo=export versione=1
-- Rivedere prima del commit; non modificare dopo l'applicazione (il checksum è registrato).

-- crea tabella export_jobs
CREATE TABLE "export_jobs" (
    "id" uuid NOT NULL DEFAULT gen_random_uuid(),
    "blog_id" uuid NOT NULL REFERENCES "blogs" ("id") ON DELETE CASCADE,
    "user_id" uuid NOT NULL REFERENCES "users" ("id") ON DELETE CASCADE,
    "format" varchar(16) NOT NULL,
    "options" jsonb NOT NULL DEFAULT '{}',
    "status" varchar(16) NOT NULL DEFAULT 'queued',
    "file_key" varchar(512),
    "file_size" bigint NOT NULL DEFAULT 0,
    "items_count" integer NOT NULL DEFAULT 0,
    "media_count" integer NOT NULL DEFAULT 0,
    "media_skipped" integer NOT NULL DEFAULT 0,
    "error" text,
    "started_at" timestamptz,
    "finished_at" timestamptz,
    "expires_at" timestamptz,
    "created_at" timestamptz NOT NULL DEFAULT now(),
    "updated_at" timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY ("id")
);
CREATE INDEX "ix_export_jobs_blog_id_created_at" ON "export_jobs" ("blog_id", "created_at");
CREATE INDEX "ix_export_jobs_user_id" ON "export_jobs" ("user_id");
CREATE INDEX "ix_export_jobs_status_expires_at" ON "export_jobs" ("status", "expires_at");
