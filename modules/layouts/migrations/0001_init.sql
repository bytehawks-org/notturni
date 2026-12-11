-- noct: generato da `noct-ctl migrate generate` — modulo=layouts versione=1
-- Rivedere prima del commit; non modificare dopo l'applicazione (il checksum è registrato).

-- crea tabella platform_layouts
CREATE TABLE "platform_layouts" (
    "id" uuid NOT NULL DEFAULT gen_random_uuid(),
    "page" varchar(40) NOT NULL,
    "layout" jsonb NOT NULL,
    "updated_by_id" uuid REFERENCES "users" ("id") ON DELETE SET NULL,
    "created_at" timestamptz NOT NULL DEFAULT now(),
    "updated_at" timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY ("id"),
    CONSTRAINT "uq_platform_layout_page" UNIQUE ("page")
);

-- crea tabella space_layouts
CREATE TABLE "space_layouts" (
    "id" uuid NOT NULL DEFAULT gen_random_uuid(),
    "blog_id" uuid NOT NULL REFERENCES "blogs" ("id") ON DELETE CASCADE,
    "page" varchar(40) NOT NULL,
    "layout" jsonb NOT NULL,
    "updated_by_id" uuid REFERENCES "users" ("id") ON DELETE SET NULL,
    "created_at" timestamptz NOT NULL DEFAULT now(),
    "updated_at" timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY ("id"),
    CONSTRAINT "uq_space_layout_page" UNIQUE ("blog_id", "page")
);
