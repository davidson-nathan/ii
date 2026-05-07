-- Migration: Normalize source_type and source_name values
-- Version: 002
-- Date: 2025-05-06
-- Description: Convert legacy "github"/"gitlab" to "git-github"/"git-gitlab"
--              and ensure source_name is never empty

BEGIN TRANSACTION;

-- Step 1: Normalize legacy github source_type
UPDATE packages
SET source_type = 'git-github'
WHERE source_type IN ('github', 'git');

-- Step 2: Normalize legacy gitlab source_type
UPDATE packages
SET source_type = 'git-gitlab'
WHERE source_type = 'gitlab';

-- Step 3: Normalize empty source_name for git packages
UPDATE packages
SET source_name = 'git-github'
WHERE source_type = 'git-github' AND (source_name = '' OR source_name IS NULL);

UPDATE packages
SET source_name = 'git-gitlab'
WHERE source_type = 'git-gitlab' AND (source_name = '' OR source_name IS NULL);

-- Step 4: Normalize empty source_name for other package types
UPDATE packages
SET source_name = 'tar'
WHERE source_type = 'tar' AND (source_name = '' OR source_name IS NULL);

UPDATE packages
SET source_name = 'url'
WHERE source_type = 'url' AND (source_name = '' OR source_name IS NULL);

UPDATE packages
SET source_name = 'appimage'
WHERE source_type = 'appimage' AND (source_name = '' OR source_name IS NULL);

UPDATE packages
SET source_name = 'native'
WHERE source_type = 'native' AND (source_name = '' OR source_name IS NULL);

UPDATE packages
SET source_name = 'flatpak'
WHERE source_type = 'flatpak' AND (source_name = '' OR source_name IS NULL);

UPDATE packages
SET source_name = 'cross-deb'
WHERE source_type = 'cross-deb' AND (source_name = '' OR source_name IS NULL);

UPDATE packages
SET source_name = 'cross-rpm'
WHERE source_type = 'cross-rpm' AND (source_name = '' OR source_name IS NULL);

UPDATE packages
SET source_name = 'cross-zst'
WHERE source_type = 'cross-zst' AND (source_name = '' OR source_name IS NULL);

-- Step 5: Create backup table before duplicate removal
CREATE TABLE IF NOT EXISTS packages_backup_002 AS
SELECT * FROM packages;

-- Step 6: Identify and remove duplicates (keep newest by id)
-- First, identify duplicates based on name + source_type + slot (ignoring source_name variations)
CREATE TEMPORARY TABLE duplicates_to_remove AS
SELECT id
FROM packages
WHERE (name, source_type, slot) IN (
    SELECT name, source_type, slot
    FROM packages
    GROUP BY name, source_type, slot
    HAVING COUNT(*) > 1
)
AND id NOT IN (
    SELECT MAX(id)
    FROM packages
    GROUP BY name, source_type, slot
    HAVING COUNT(*) > 1
);

-- Step 7: Remove duplicates (cascade will handle related tables)
DELETE FROM packages
WHERE id IN (SELECT id FROM duplicates_to_remove);

DROP TABLE duplicates_to_remove;

COMMIT;

-- Verification queries (can be run separately):
-- SELECT source_type, COUNT(*) FROM packages GROUP BY source_type;
-- SELECT name, source_type, slot, COUNT(*) as cnt FROM packages GROUP BY name, source_type, slot HAVING cnt > 1;

-- Rollback procedure (if needed):
-- DELETE FROM packages;
-- INSERT INTO packages SELECT * FROM packages_backup_002;
-- DROP TABLE packages_backup_002;