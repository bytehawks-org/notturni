-- noct: generato da `noct-ctl migrate generate` — modulo=snippets versione=1
-- Rivedere prima del commit; non modificare dopo l'applicazione (il checksum è registrato).

-- crea tabella platform_snippets
CREATE TABLE "platform_snippets" (
    "id" uuid NOT NULL DEFAULT gen_random_uuid(),
    "name" varchar(40) NOT NULL,
    "description" varchar(300) NOT NULL DEFAULT '',
    "params" jsonb NOT NULL DEFAULT '[]',
    "template_html" text NOT NULL,
    "template_text" text NOT NULL DEFAULT '',
    "updated_by_id" uuid REFERENCES "users" ("id") ON DELETE SET NULL,
    "created_at" timestamptz NOT NULL DEFAULT now(),
    "updated_at" timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY ("id"),
    CONSTRAINT "uq_platform_snippet_name" UNIQUE ("name")
);

-- crea tabella space_snippets
CREATE TABLE "space_snippets" (
    "id" uuid NOT NULL DEFAULT gen_random_uuid(),
    "blog_id" uuid NOT NULL REFERENCES "blogs" ("id") ON DELETE CASCADE,
    "name" varchar(40) NOT NULL,
    "description" varchar(300) NOT NULL DEFAULT '',
    "params" jsonb NOT NULL DEFAULT '[]',
    "template_html" text NOT NULL,
    "template_text" text NOT NULL DEFAULT '',
    "updated_by_id" uuid REFERENCES "users" ("id") ON DELETE SET NULL,
    "created_at" timestamptz NOT NULL DEFAULT now(),
    "updated_at" timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY ("id"),
    CONSTRAINT "uq_space_snippet_name" UNIQUE ("blog_id", "name")
);
