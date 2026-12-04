-- noct: generato da `noct-ctl migrate generate` — modulo=federation versione=4
-- Rivedere prima del commit; non modificare dopo l'applicazione (il checksum è registrato).

-- crea enum federation_link_direction
CREATE TYPE "federation_link_direction" AS ENUM ('outbound', 'inbound');

-- crea enum federation_link_mode
CREATE TYPE "federation_link_mode" AS ENUM ('one_way', 'two_way');

-- crea enum federation_link_state
CREATE TYPE "federation_link_state" AS ENUM ('pending_out', 'pending_in', 'active', 'rejected', 'cancelled', 'expired', 'revoked');

-- crea enum federation_notice_state
CREATE TYPE "federation_notice_state" AS ENUM ('proposed', 'confirmed', 'dismissed');

-- crea tabella federation_block_notices
CREATE TABLE "federation_block_notices" (
    "id" uuid NOT NULL DEFAULT gen_random_uuid(),
    "sender_fqdn" varchar(260) NOT NULL,
    "blocked_fqdn" varchar(260) NOT NULL,
    "state" "federation_notice_state" NOT NULL DEFAULT 'proposed',
    "decided_at" timestamptz,
    "created_at" timestamptz NOT NULL DEFAULT now(),
    "updated_at" timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY ("id"),
    CONSTRAINT "uq_federation_block_notice" UNIQUE ("sender_fqdn", "blocked_fqdn")
);
CREATE INDEX "ix_federation_block_notices_state_created_at" ON "federation_block_notices" ("state", "created_at");

-- crea tabella federation_links
CREATE TABLE "federation_links" (
    "id" uuid NOT NULL,
    "peer_fqdn" varchar(260) NOT NULL,
    "direction" "federation_link_direction" NOT NULL,
    "requested_mode" "federation_link_mode" NOT NULL,
    "mode" "federation_link_mode",
    "peer_kind" "federation_peer_kind" NOT NULL,
    "state" "federation_link_state" NOT NULL,
    "share_out" boolean NOT NULL DEFAULT false,
    "share_in" boolean NOT NULL DEFAULT false,
    "message" varchar(500),
    "decided_at" timestamptz,
    "expires_at" timestamptz NOT NULL,
    "cooldown_until" timestamptz,
    "delivered" boolean NOT NULL DEFAULT false,
    "notice_due" boolean NOT NULL DEFAULT false,
    "notice_attempts" integer NOT NULL DEFAULT 0,
    "created_at" timestamptz NOT NULL DEFAULT now(),
    "updated_at" timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY ("id")
);
CREATE INDEX "ix_federation_links_peer_fqdn_created_at" ON "federation_links" ("peer_fqdn", "created_at");
CREATE INDEX "ix_federation_links_state" ON "federation_links" ("state");

-- crea tabella federation_settings
CREATE TABLE "federation_settings" (
    "id" integer NOT NULL DEFAULT 1,
    "accept_solo_joins" boolean NOT NULL DEFAULT false,
    "created_at" timestamptz NOT NULL DEFAULT now(),
    "updated_at" timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY ("id")
);

-- aggiunge colonna federation_peers.blocked_at
ALTER TABLE "federation_peers" ADD COLUMN "blocked_at" timestamptz;

-- aggiunge colonna federation_peers.cache_epoch
ALTER TABLE "federation_peers" ADD COLUMN "cache_epoch" bigint NOT NULL DEFAULT 0;
