-- noct: generato da `noct-ctl migrate generate` — modulo=directory versione=1
-- Rivedere prima del commit; non modificare dopo l'applicazione (il checksum è registrato).

-- crea enum directory_entry_status
CREATE TYPE "directory_entry_status" AS ENUM ('active', 'unreachable');

-- crea tabella directory_entries
CREATE TABLE "directory_entries" (
    "fqdn" varchar(260) NOT NULL,
    "domain" varchar(260) NOT NULL,
    "name" varchar(120) NOT NULL,
    "description" varchar(300) NOT NULL DEFAULT '',
    "languages" jsonb NOT NULL,
    "protocol_versions" jsonb NOT NULL,
    "keys" jsonb NOT NULL,
    "dnssec" boolean,
    "software_version" varchar(64) NOT NULL DEFAULT '',
    "status" "directory_entry_status" NOT NULL DEFAULT 'active',
    "registered_at" timestamptz NOT NULL DEFAULT now(),
    "last_verified_at" timestamptz NOT NULL,
    "checked_at" timestamptz NOT NULL DEFAULT now(),
    "failing_since" timestamptz,
    "revoked" boolean NOT NULL DEFAULT false,
    "created_at" timestamptz NOT NULL DEFAULT now(),
    "updated_at" timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY ("fqdn")
);
CREATE INDEX "ix_directory_entries_domain" ON "directory_entries" ("domain");
CREATE INDEX "ix_directory_entries_checked_at" ON "directory_entries" ("checked_at");

-- crea tabella directory_snapshots
CREATE TABLE "directory_snapshots" (
    "seq" bigint NOT NULL,
    "body" text NOT NULL,
    "signature" varchar(86) NOT NULL,
    "kid" varchar(16) NOT NULL,
    "created_at" timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY ("seq")
);
