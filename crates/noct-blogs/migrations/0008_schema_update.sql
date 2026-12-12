-- noct: generato da `noct-ctl migrate generate` — modulo=blogs versione=8
-- Rivedere prima del commit; non modificare dopo l'applicazione (il checksum è registrato).

-- aggiunge colonna blogs.wiki_enabled
ALTER TABLE "blogs" ADD COLUMN "wiki_enabled" boolean NOT NULL DEFAULT false;
