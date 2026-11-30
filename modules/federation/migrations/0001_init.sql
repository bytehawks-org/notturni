-- noct: generato da `noct-ctl migrate generate` — modulo=federation versione=1
-- Rivedere prima del commit; non modificare dopo l'applicazione (il checksum è registrato).

-- crea enum federation_key_state
CREATE TYPE "federation_key_state" AS ENUM ('pending', 'active', 'retiring', 'compromised');

-- crea tabella federation_keys
CREATE TABLE "federation_keys" (
    "kid" varchar(16) NOT NULL,
    "public_key" varchar(43) NOT NULL,
    "sealed_private_key" text,
    "state" "federation_key_state" NOT NULL,
    "not_after" timestamptz,
    "created_at" timestamptz NOT NULL DEFAULT now(),
    "updated_at" timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY ("kid")
);
