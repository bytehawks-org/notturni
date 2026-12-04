-- noct: generato da `noct-ctl migrate generate` — modulo=federation versione=3
-- Rivedere prima del commit; non modificare dopo l'applicazione (il checksum è registrato).

-- crea enum federation_peer_kind
CREATE TYPE "federation_peer_kind" AS ENUM ('solo', 'platform');

-- crea tabella federation_peers
CREATE TABLE "federation_peers" (
    "fqdn" varchar(260) NOT NULL,
    "kind" "federation_peer_kind",
    "name" varchar(256),
    "verified_keys" jsonb,
    "verified_at" timestamptz,
    "last_refresh_attempt" timestamptz,
    "consecutive_failures" integer NOT NULL DEFAULT 0,
    "last_failure_at" timestamptz,
    "last_failure" varchar(32),
    "blocked" boolean NOT NULL DEFAULT false,
    "created_at" timestamptz NOT NULL DEFAULT now(),
    "updated_at" timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY ("fqdn")
);
