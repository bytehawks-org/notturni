-- noct: generato da `noct-ctl migrate generate` — modulo=media versione=3
-- Rivedere prima del commit; non modificare dopo l'applicazione (il checksum è registrato).

-- aggiunge colonna media_files.tags
ALTER TABLE "media_files" ADD COLUMN "tags" text[] NOT NULL DEFAULT '{}';
