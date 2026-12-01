-- noct: generato da `noct-ctl migrate generate` — modulo=auth versione=3
-- Rivedere prima del commit; non modificare dopo l'applicazione (il checksum è registrato).

-- reader_signups.username: ammette NULL
ALTER TABLE "reader_signups" ALTER COLUMN "username" DROP NOT NULL;

-- reader_signups.hashed_password: ammette NULL
ALTER TABLE "reader_signups" ALTER COLUMN "hashed_password" DROP NOT NULL;

-- aggiunge colonna reader_signups.last_sent_at
ALTER TABLE "reader_signups" ADD COLUMN "last_sent_at" timestamptz NOT NULL DEFAULT now();
