-- noct: generato da `noct-ctl migrate generate` — modulo=newsletter versione=2
-- Rivedere prima del commit; non modificare dopo l'applicazione (il checksum è registrato).

-- crea tabella newsletter_smtp_blog
CREATE TABLE "newsletter_smtp_blog" (
    "blog_id" uuid NOT NULL REFERENCES "blogs" ("id") ON DELETE CASCADE,
    "configured_by_id" uuid NOT NULL REFERENCES "users" ("id") ON DELETE CASCADE,
    "host" varchar(255) NOT NULL,
    "port" integer NOT NULL,
    "security" varchar(10) NOT NULL,
    "username" varchar(255),
    "password_sealed" text,
    "from_email" varchar(255) NOT NULL,
    "created_at" timestamptz NOT NULL DEFAULT now(),
    "updated_at" timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY ("blog_id")
);

-- crea tabella newsletter_smtp_user
CREATE TABLE "newsletter_smtp_user" (
    "user_id" uuid NOT NULL REFERENCES "users" ("id") ON DELETE CASCADE,
    "host" varchar(255) NOT NULL,
    "port" integer NOT NULL,
    "security" varchar(10) NOT NULL,
    "username" varchar(255),
    "password_sealed" text,
    "from_email" varchar(255) NOT NULL,
    "created_at" timestamptz NOT NULL DEFAULT now(),
    "updated_at" timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY ("user_id")
);

-- aggiunge colonna newsletter_platform_settings.custom_smtp_allowed
ALTER TABLE "newsletter_platform_settings" ADD COLUMN "custom_smtp_allowed" boolean NOT NULL DEFAULT false;
