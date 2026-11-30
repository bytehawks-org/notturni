-- noct: generato da `noct-ctl migrate generate` — modulo=federation versione=8
-- Rivedere prima del commit; non modificare dopo l'applicazione (il checksum è registrato).

-- crea tabella federation_directory_registrations
CREATE TABLE "federation_directory_registrations" (
    "authority" varchar(260) NOT NULL,
    "maybe_listed" boolean NOT NULL DEFAULT false,
    "registered_at" timestamptz,
    "last_attempt_at" timestamptz,
    "next_attempt_at" timestamptz NOT NULL DEFAULT now(),
    "last_error" varchar(64),
    "created_at" timestamptz NOT NULL DEFAULT now(),
    "updated_at" timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY ("authority")
);

-- crea tabella federation_directory_replica
CREATE TABLE "federation_directory_replica" (
    "id" integer NOT NULL DEFAULT 1,
    "authority" varchar(260) NOT NULL,
    "seq" bigint NOT NULL,
    "body" text NOT NULL,
    "signature" varchar(86) NOT NULL,
    "kid" varchar(16) NOT NULL,
    "generated_at" timestamptz NOT NULL,
    "expires_at" timestamptz NOT NULL,
    "fetched_at" timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY ("id")
);

-- crea tabella federation_directory_sync
CREATE TABLE "federation_directory_sync" (
    "id" integer NOT NULL DEFAULT 1,
    "last_attempt_at" timestamptz NOT NULL,
    "next_attempt_at" timestamptz NOT NULL,
    "last_error" varchar(64),
    PRIMARY KEY ("id")
);
