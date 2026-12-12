-- Contract step of the anonymous email migration (expand: 0.3.2, `author_email_hash` + hourly backfill job).
-- The clear emails were converted by the job `comments.backfill_email_hash`, removed in this release together
-- with the column. An instance that skipped the releases with the job may still hold clear emails: the
-- migration stops instead of dropping them, so the blocks of their authors are not lost. Fix: run any release
-- from 0.3.2 to 0.3.15 until the job has emptied the column, then upgrade again.
DO $$
BEGIN
    IF EXISTS (SELECT 1 FROM "comments" WHERE "author_email" IS NOT NULL) THEN
        RAISE EXCEPTION 'comments.author_email contiene ancora email in chiaro: avvia prima una release tra 0.3.2 e 0.3.15 finché il job comments.backfill_email_hash non le ha convertite, poi aggiorna di nuovo';
    END IF;
END $$;
ALTER TABLE "comments" DROP COLUMN IF EXISTS "author_email";
