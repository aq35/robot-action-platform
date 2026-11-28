-- User profiles (personal data) moved to user-service (docs/adr/0019).
-- The ledger keeps accounts.owner_user_id as an opaque id only: no foreign key
-- into a table holding personal data, and no personal data in this database.
--
-- Refuse to drop profiles. The lock prevents a concurrent insert between the
-- empty-table check and the drop. Non-empty databases need a separate migration.
DO $$
BEGIN
    LOCK TABLE users IN ACCESS EXCLUSIVE MODE;
    IF EXISTS (SELECT 1 FROM users) THEN
        RAISE EXCEPTION 'users table is not empty; stop and plan profile migration';
    END IF;
    ALTER TABLE accounts DROP CONSTRAINT accounts_owner_user_id_fkey;
    DROP TABLE users;
END $$;
