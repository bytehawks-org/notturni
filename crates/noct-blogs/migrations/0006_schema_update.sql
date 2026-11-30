-- noct: generato da `noct-ctl migrate generate` — modulo=blogs versione=6
-- Rivedere prima del commit; non modificare dopo l'applicazione (il checksum è registrato).

-- aggiunge colonna blogs.cover_image_format
ALTER TABLE "blogs" ADD COLUMN "cover_image_format" varchar(16) NOT NULL DEFAULT 'panoramic';

-- aggiunge colonna blogs.cover_image_focus_y
ALTER TABLE "blogs" ADD COLUMN "cover_image_focus_y" integer NOT NULL DEFAULT 50;
