-- noct: generato da `noct-ctl migrate generate` — modulo=blogs versione=9
-- Rivedere prima del commit; non modificare dopo l'applicazione (il checksum è registrato).

-- aggiunge colonna blogs.public_history_enabled
ALTER TABLE "blogs" ADD COLUMN "public_history_enabled" boolean NOT NULL DEFAULT false;
