-- noct: generato da `noct-ctl migrate generate` — modulo=platform versione=6
-- Rivedere prima del commit; non modificare dopo l'applicazione (il checksum è registrato).

-- crea tabella instance_settings
CREATE TABLE "instance_settings" (
    "section" varchar(32) NOT NULL,
    "data" jsonb NOT NULL DEFAULT '{}',
    "secrets" text,
    "updated_at" timestamptz NOT NULL DEFAULT now(),
    "updated_by_id" uuid REFERENCES "users" ("id") ON DELETE SET NULL,
    PRIMARY KEY ("section")
);
