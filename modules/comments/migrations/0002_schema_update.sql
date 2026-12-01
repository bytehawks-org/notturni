-- noct: generato da `noct-ctl migrate generate` — modulo=comments versione=2
-- Rivedere prima del commit; non modificare dopo l'applicazione (il checksum è registrato).

-- crea tabella comment_reports
CREATE TABLE "comment_reports" (
    "id" uuid NOT NULL DEFAULT gen_random_uuid(),
    "comment_id" uuid NOT NULL REFERENCES "comments" ("id") ON DELETE CASCADE,
    "reporter_id" uuid NOT NULL REFERENCES "users" ("id") ON DELETE CASCADE,
    "note" varchar(1000) NOT NULL,
    "created_at" timestamptz NOT NULL DEFAULT now(),
    "updated_at" timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY ("id"),
    CONSTRAINT "uq_comment_report_per_reporter" UNIQUE ("comment_id", "reporter_id")
);
CREATE INDEX "ix_comment_reports_comment_id" ON "comment_reports" ("comment_id");
