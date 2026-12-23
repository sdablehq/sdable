CREATE TABLE exploration_experiments(
    id TEXT PRIMARY KEY NOT NULL,
    space TEXT NOT NULL REFERENCES exploration_spaces(id),
    title TEXT NOT NULL,
    source TEXT,
    created INTEGER NOT NULL,
    revision INTEGER NOT NULL DEFAULT 1 CHECK(revision>0),
    finished INTEGER
);
CREATE INDEX exploration_experiment_space ON exploration_experiments(space,created);
CREATE TABLE exploration_works(
    id TEXT PRIMARY KEY NOT NULL,
    experiment TEXT NOT NULL REFERENCES exploration_experiments(id),
    format TEXT NOT NULL CHECK(format IN ('web','document'))
);
CREATE INDEX exploration_works_experiment ON exploration_works(experiment);
CREATE TABLE exploration_editions(
    id TEXT PRIMARY KEY NOT NULL,
    artifact TEXT NOT NULL REFERENCES exploration_works(id),
    number INTEGER NOT NULL CHECK(number>0),
    title TEXT NOT NULL,
    entry TEXT NOT NULL,
    source TEXT,
    created INTEGER NOT NULL,
    manifest TEXT NOT NULL,
    finalized INTEGER NOT NULL DEFAULT 0 CHECK(finalized IN (0,1)),
    released INTEGER,
    UNIQUE(artifact,number),
    CHECK(released IS NULL OR NOT finalized)
);
CREATE UNIQUE INDEX exploration_one_final ON exploration_editions(artifact) WHERE finalized;
CREATE TABLE exploration_holds(
    version TEXT NOT NULL REFERENCES exploration_editions(id),
    owner TEXT NOT NULL,
    PRIMARY KEY(version, owner)
);
CREATE TABLE exploration_blobs(
    digest TEXT PRIMARY KEY NOT NULL,
    compressed BLOB NOT NULL
);
CREATE TABLE exploration_files(
    version TEXT NOT NULL REFERENCES exploration_editions(id),
    workspace INTEGER NOT NULL CHECK(workspace IN (0,1)),
    ordinal INTEGER NOT NULL,
    path TEXT NOT NULL,
    encoding TEXT NOT NULL CHECK(encoding IN ('utf8','base64')),
    digest TEXT NOT NULL REFERENCES exploration_blobs(digest),
    PRIMARY KEY(version,workspace,ordinal),
    UNIQUE(version,workspace,path)
);
CREATE INDEX exploration_file_owners ON exploration_files(digest);
CREATE TRIGGER exploration_release_blob AFTER DELETE ON exploration_files
BEGIN
    DELETE FROM exploration_blobs WHERE digest=OLD.digest AND NOT EXISTS(
        SELECT 1 FROM exploration_files WHERE digest=OLD.digest
    );
END;
CREATE TABLE exploration_steps(
    experiment TEXT NOT NULL REFERENCES exploration_experiments(id),
    revision INTEGER NOT NULL,
    action TEXT NOT NULL,
    result TEXT NOT NULL,
    source TEXT,
    recorder TEXT NOT NULL,
    citation INTEGER REFERENCES exploration_versions(id),
    quote TEXT,
    created INTEGER NOT NULL,
    PRIMARY KEY(experiment,revision)
);
