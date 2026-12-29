PRAGMA journal_mode=WAL;
PRAGMA synchronous=FULL;
PRAGMA foreign_keys=ON;
CREATE TABLE IF NOT EXISTS meta (
    singleton INTEGER PRIMARY KEY CHECK(singleton=1),
    version INTEGER NOT NULL,
    seq INTEGER,
    device TEXT NOT NULL DEFAULT '{}'
);
INSERT OR IGNORE INTO meta(singleton,version) VALUES(1,1);
CREATE TABLE IF NOT EXISTS last_sync (
    singleton INTEGER PRIMARY KEY CHECK(singleton=1), finished INTEGER NOT NULL
);
CREATE TRIGGER IF NOT EXISTS sync_time AFTER UPDATE OF seq ON meta WHEN NEW.seq IS NOT NULL
BEGIN
    INSERT OR REPLACE INTO last_sync VALUES(1,unixepoch());
END;
CREATE TABLE IF NOT EXISTS records (
    kind TEXT NOT NULL, id TEXT NOT NULL, body TEXT, overlay TEXT,
    owner TEXT, target TEXT, visible TEXT GENERATED ALWAYS AS (coalesce(overlay,body)) VIRTUAL,
    UNIQUE(kind,id)
);
CREATE INDEX IF NOT EXISTS changed ON records(kind,id) WHERE overlay IS NOT NULL;
CREATE INDEX IF NOT EXISTS by_owner ON records(kind,owner);
CREATE INDEX IF NOT EXISTS by_target ON records(kind,target);
CREATE TABLE IF NOT EXISTS saves (
    clock INTEGER PRIMARY KEY AUTOINCREMENT, id TEXT NOT NULL UNIQUE,
    batch TEXT NOT NULL, report TEXT NOT NULL, place INTEGER NOT NULL,
    lane TEXT NOT NULL, stamp INTEGER NOT NULL, sent INTEGER,
    envelope TEXT NOT NULL, dependencies TEXT NOT NULL,
    stage TEXT NOT NULL, answer TEXT, wait_for INTEGER, dismissed INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX IF NOT EXISTS by_stage ON saves(stage,clock);
CREATE INDEX IF NOT EXISTS by_batch ON saves(batch,clock);
CREATE TABLE IF NOT EXISTS conflict_values (
    save TEXT NOT NULL REFERENCES saves(id) ON DELETE CASCADE,
    kind TEXT NOT NULL, record TEXT NOT NULL, field TEXT NOT NULL, current TEXT NOT NULL,
    PRIMARY KEY(save,field)
);
CREATE INDEX IF NOT EXISTS conflict_target ON conflict_values(kind,record);
CREATE TABLE IF NOT EXISTS drafts (
    id TEXT PRIMARY KEY, name TEXT NOT NULL, input TEXT NOT NULL
);
