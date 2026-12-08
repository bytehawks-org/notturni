-- noct: generato da `noct-ctl migrate generate` — modulo=posts versione=2
-- Rivedere prima del commit; non modificare dopo l'applicazione (il checksum è registrato).

-- aggiunge colonna posts.subtitle
ALTER TABLE "posts" ADD COLUMN "subtitle" varchar(255);
