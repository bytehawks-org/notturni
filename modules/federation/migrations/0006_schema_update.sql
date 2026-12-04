-- noct: generato da `noct-ctl migrate generate` — modulo=federation versione=6
-- Rivedere prima del commit; non modificare dopo l'applicazione (il checksum è registrato).

-- crea tabella federation_space_settings
CREATE TABLE "federation_space_settings" (
    "blog_id" uuid NOT NULL REFERENCES "blogs" ("id") ON DELETE CASCADE,
    "shared" boolean NOT NULL,
    "owner_id" uuid NOT NULL,
    "updated_by" uuid REFERENCES "users" ("id") ON DELETE SET NULL,
    "created_at" timestamptz NOT NULL DEFAULT now(),
    "updated_at" timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY ("blog_id")
);
