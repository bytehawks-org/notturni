-- noct: generato da `noct-ctl migrate generate` — modulo=users versione=6
-- Rivedere prima del commit; non modificare dopo l'applicazione (il checksum è registrato).

-- aggiunge colonna users.is_reader
ALTER TABLE "users" ADD COLUMN "is_reader" boolean NOT NULL DEFAULT false;
