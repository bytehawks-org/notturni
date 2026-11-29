-- noct: generato da `noct-ctl migrate generate` — modulo=blogs versione=5
-- Rivedere prima del commit; non modificare dopo l'applicazione (il checksum è registrato).

-- aggiunge colonna blogs.public_map_enabled
ALTER TABLE "blogs" ADD COLUMN "public_map_enabled" boolean NOT NULL DEFAULT false;
