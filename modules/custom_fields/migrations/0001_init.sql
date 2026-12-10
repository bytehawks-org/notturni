-- noct: generato da `noct-ctl migrate generate` — modulo=custom_fields versione=1
-- Rivedere prima del commit; non modificare dopo l'applicazione (il checksum è registrato).

-- crea tabella space_custom_fields
CREATE TABLE "space_custom_fields" (
    "id" uuid NOT NULL DEFAULT gen_random_uuid(),
    "blog_id" uuid NOT NULL REFERENCES "blogs" ("id") ON DELETE CASCADE,
    "key" varchar(40) NOT NULL,
    "label" varchar(80) NOT NULL,
    "field_type" varchar(16) NOT NULL,
    "options" text[] NOT NULL DEFAULT '{}',
    "help" varchar(200) NOT NULL DEFAULT '',
    "public" boolean NOT NULL DEFAULT true,
    "position" integer NOT NULL DEFAULT 0,
    "created_at" timestamptz NOT NULL DEFAULT now(),
    "updated_at" timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY ("id"),
    CONSTRAINT "uq_custom_field_blog_key" UNIQUE ("blog_id", "key")
);

-- crea tabella post_custom_values
CREATE TABLE "post_custom_values" (
    "post_id" uuid NOT NULL REFERENCES "posts" ("id") ON DELETE CASCADE,
    "field_id" uuid NOT NULL REFERENCES "space_custom_fields" ("id") ON DELETE CASCADE,
    "value" text NOT NULL,
    PRIMARY KEY ("post_id", "field_id")
);
CREATE INDEX "ix_post_custom_values_field_id" ON "post_custom_values" ("field_id");
