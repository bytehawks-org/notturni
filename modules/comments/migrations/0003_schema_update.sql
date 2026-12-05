-- noct: generato da `noct-ctl migrate generate` — modulo=comments versione=3
-- Rivedere prima del commit; non modificare dopo l'applicazione (il checksum è registrato).

-- aggiunge colonna comments.author_email_hash
ALTER TABLE "comments" ADD COLUMN "author_email_hash" varchar(64);
