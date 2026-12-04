-- noct: generato da `noct-ctl migrate generate` — modulo=gdpr versione=2
-- Rivedere prima del commit; non modificare dopo l'applicazione (il checksum è registrato).

-- crea tabella gdpr_pending_object_deletions
CREATE TABLE "gdpr_pending_object_deletions" (
    "id" uuid NOT NULL DEFAULT gen_random_uuid(),
    "bucket" varchar(63) NOT NULL,
    "key" varchar(512) NOT NULL,
    "attempts" integer NOT NULL DEFAULT 0,
    "last_error" text,
    "next_attempt_at" timestamptz NOT NULL DEFAULT now(),
    "created_at" timestamptz NOT NULL DEFAULT now(),
    "deleted_at" timestamptz,
    PRIMARY KEY ("id")
);
CREATE INDEX "ix_gdpr_pending_object_deletions_deleted_at_next_attempt_at" ON "gdpr_pending_object_deletions" ("deleted_at", "next_attempt_at");
