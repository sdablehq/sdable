-- A working copy has one stable identity per experiment. Snapshot files and
-- live files share content-addressed blobs, never mutable metadata.
CREATE TABLE exploration_workspaces(
    experiment TEXT PRIMARY KEY NOT NULL REFERENCES exploration_experiments(id),
    revision INTEGER NOT NULL CHECK(revision>0),
    format TEXT NOT NULL CHECK(format IN ('web','document')),
    title TEXT NOT NULL,
    entry TEXT NOT NULL,
    source TEXT,
    updated INTEGER NOT NULL,
    manifest TEXT NOT NULL
);
CREATE TABLE exploration_workspace_files(
    experiment TEXT NOT NULL REFERENCES exploration_workspaces(experiment) ON DELETE CASCADE,
    workspace INTEGER NOT NULL CHECK(workspace IN (0,1)),
    ordinal INTEGER NOT NULL,
    path TEXT NOT NULL,
    encoding TEXT NOT NULL CHECK(encoding IN ('utf8','base64')),
    digest TEXT NOT NULL REFERENCES exploration_blobs(digest),
    PRIMARY KEY(experiment,workspace,ordinal),
    UNIQUE(experiment,workspace,path)
);
CREATE INDEX exploration_workspace_blobs ON exploration_workspace_files(digest);
DROP TRIGGER exploration_release_blob;
CREATE TRIGGER exploration_release_blob AFTER DELETE ON exploration_files
BEGIN
    DELETE FROM exploration_blobs WHERE digest=OLD.digest
        AND NOT EXISTS(SELECT 1 FROM exploration_files WHERE digest=OLD.digest)
        AND NOT EXISTS(SELECT 1 FROM exploration_workspace_files WHERE digest=OLD.digest);
END;
CREATE TRIGGER exploration_release_working_blob AFTER DELETE ON exploration_workspace_files
BEGIN
    DELETE FROM exploration_blobs WHERE digest=OLD.digest
        AND NOT EXISTS(SELECT 1 FROM exploration_files WHERE digest=OLD.digest)
        AND NOT EXISTS(SELECT 1 FROM exploration_workspace_files WHERE digest=OLD.digest);
END;

-- Assignment provenance is independent of inherited message history.
CREATE TABLE exploration_dispatches(
    session TEXT PRIMARY KEY NOT NULL REFERENCES exploration_sessions(session) ON DELETE CASCADE,
    origin TEXT NOT NULL
);

-- Keep every existing publication readable under its original identifier.
CREATE TEMP TABLE working_seeds AS
    SELECT x.id AS experiment, x.revision, (
        SELECT e.id FROM exploration_works w JOIN exploration_editions e ON e.artifact=w.id
        WHERE w.experiment=x.id AND e.released IS NULL
        ORDER BY e.created DESC, e.rowid DESC LIMIT 1
    ) AS version FROM exploration_experiments x WHERE x.finished IS NULL;
INSERT INTO exploration_workspaces(experiment,revision,format,title,entry,source,updated,manifest)
    SELECT s.experiment,s.revision,w.format,e.title,e.entry,e.source,e.created,e.manifest
    FROM working_seeds s JOIN exploration_editions e ON e.id=s.version JOIN exploration_works w ON w.id=e.artifact;
INSERT INTO exploration_workspace_files(experiment,workspace,ordinal,path,encoding,digest)
    SELECT s.experiment,f.workspace,f.ordinal,f.path,f.encoding,f.digest
    FROM working_seeds s JOIN exploration_files f ON f.version=s.version;
DELETE FROM exploration_files WHERE workspace AND version IN (SELECT version FROM working_seeds);
DROP TABLE working_seeds;
