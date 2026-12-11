-- noct: generato da `noct-ctl migrate generate` — modulo=posts versione=4
-- Rivedere prima del commit; non modificare dopo l'applicazione (il checksum è registrato).

-- aggiunge colonna posts.password_hash
ALTER TABLE "posts" ADD COLUMN "password_hash" text;
