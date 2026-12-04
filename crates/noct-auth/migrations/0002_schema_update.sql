-- noct: generato da `noct-ctl migrate generate` — modulo=auth versione=2
-- Rivedere prima del commit; non modificare dopo l'applicazione (il checksum è registrato).

-- crea tabella reader_signups
CREATE TABLE "reader_signups" (
    "id" uuid NOT NULL DEFAULT gen_random_uuid(),
    "email" varchar(255) NOT NULL,
    "username" varchar(32) NOT NULL,
    "hashed_password" varchar(255) NOT NULL,
    "expires_at" timestamptz NOT NULL,
    "attempts" integer NOT NULL DEFAULT 0,
    "created_at" timestamptz NOT NULL DEFAULT now(),
    "updated_at" timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY ("id"),
    CONSTRAINT "uq_reader_signups_email" UNIQUE ("email")
);
CREATE INDEX "ix_reader_signups_expires_at" ON "reader_signups" ("expires_at");
