-- noct: generato da `noct-ctl migrate generate` — modulo=custom_domains versione=2
-- Rivedere prima del commit; non modificare dopo l'applicazione (il checksum è registrato).

-- crea tabella blog_domains
CREATE TABLE "blog_domains" (
    "id" uuid NOT NULL DEFAULT gen_random_uuid(),
    "blog_id" uuid NOT NULL REFERENCES "blogs" ("id") ON DELETE CASCADE,
    "domain" varchar(255) NOT NULL,
    "verification_token" varchar(64) NOT NULL,
    "status" "custom_domain_status" NOT NULL DEFAULT 'pending',
    "verified_at" timestamptz,
    "created_by_id" uuid REFERENCES "users" ("id") ON DELETE SET NULL,
    "created_at" timestamptz NOT NULL DEFAULT now(),
    "updated_at" timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY ("id"),
    CONSTRAINT "uq_blog_domains_blog" UNIQUE ("blog_id"),
    CONSTRAINT "uq_blog_domains_domain" UNIQUE ("domain")
);
