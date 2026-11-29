-- noct: generato da `noct-ctl migrate generate` — modulo=media versione=2
-- Rivedere prima del commit; non modificare dopo l'applicazione (il checksum è registrato).

-- aggiunge colonna media_files.title
ALTER TABLE "media_files" ADD COLUMN "title" varchar(200) NOT NULL DEFAULT '';
