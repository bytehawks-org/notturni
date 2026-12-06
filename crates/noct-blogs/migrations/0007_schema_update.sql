-- noct: generato da `noct-ctl migrate generate` — modulo=blogs versione=7
-- Rivedere prima del commit; non modificare dopo l'applicazione (il checksum è registrato).

-- aggiunge colonna blogs.public_bibliography_enabled
ALTER TABLE "blogs" ADD COLUMN "public_bibliography_enabled" boolean NOT NULL DEFAULT true;

-- aggiunge colonna blogs.public_media_enabled
ALTER TABLE "blogs" ADD COLUMN "public_media_enabled" boolean NOT NULL DEFAULT true;

-- aggiunge colonna blogs.public_links_enabled
ALTER TABLE "blogs" ADD COLUMN "public_links_enabled" boolean NOT NULL DEFAULT true;
