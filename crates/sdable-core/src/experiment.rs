use crate::error::ErrorInput;
use material_bundle::File;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

mod material;
mod read;
pub use read::ArtifactRead;
pub(crate) use read::{detail, list, recent, workspace};

type Result<T> = std::result::Result<T, ErrorInput>;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "kind",
    deny_unknown_fields
)]
pub enum Operation {
    StartExperiment {
        #[serde(default)]
        space: String,
        title: String,
    },
    UpdateExperiment {
        #[serde(default)]
        space: String,
        experiment: String,
        revision: i64,
        title: String,
        format: Format,
        entry: String,
        files: Vec<File>,
        #[serde(default)]
        workspace: Vec<File>,
    },
    ExtractArtifact {
        #[serde(default)]
        space: String,
        experiment: String,
        revision: i64,
        quote: Option<String>,
    },
    FinishExperiment {
        #[serde(default)]
        space: String,
        experiment: String,
        revision: i64,
        #[serde(default)]
        keep: Vec<String>,
        quote: Option<String>,
    },
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Web,
    Document,
}

pub(crate) struct Origin<'a> {
    pub source: Option<&'a str>,
    pub recorder: &'a str,
    pub citation: Option<i64>,
    pub stamp: i64,
}

impl Operation {
    pub fn space(&self) -> &str {
        match self {
            Self::StartExperiment { space, .. }
            | Self::UpdateExperiment { space, .. }
            | Self::ExtractArtifact { space, .. }
            | Self::FinishExperiment { space, .. } => space,
        }
    }
    pub fn experiment(&self) -> Option<&str> {
        match self {
            Self::StartExperiment { .. } => None,
            Self::UpdateExperiment { experiment, .. }
            | Self::ExtractArtifact { experiment, .. }
            | Self::FinishExperiment { experiment, .. } => Some(experiment),
        }
    }
    pub(crate) fn needs_confirmation(&self) -> bool {
        matches!(
            self,
            Self::ExtractArtifact { .. } | Self::FinishExperiment { .. }
        )
    }
    pub(crate) fn quote(&self) -> Option<&str> {
        match self {
            Self::ExtractArtifact { quote, .. } | Self::FinishExperiment { quote, .. } => {
                quote.as_deref()
            }
            _ => None,
        }
    }
    pub(crate) fn target(&self, command: &str) -> String {
        match self {
            Self::StartExperiment { .. } => {
                format!("experiment-{}", material_bundle::digest(command))
            }
            Self::ExtractArtifact { .. } => format!("version-{}", material_bundle::digest(command)),
            Self::UpdateExperiment { experiment, .. }
            | Self::FinishExperiment { experiment, .. } => experiment.clone(),
        }
    }
    pub(crate) fn apply(&self, db: &Connection, target: &str, origin: Origin<'_>) -> Result<()> {
        let Origin {
            source,
            recorder,
            citation,
            stamp,
        } = origin;
        let space = self.space();
        let (experiment, revision, action) = match self {
            Self::StartExperiment { title, .. } => {
                db.execute("INSERT INTO exploration_experiments(id,origin_space,title,source,created) VALUES(?1,CASE WHEN ?4 IS NULL OR EXISTS(
                        SELECT 1 FROM exploration_sessions WHERE session=?4 AND space=?2
                    ) THEN nullif(?2,'') END,?3,?4,?5)",
                    params![target,space,checked_title(title)?,source,stamp])?;
                if !space.is_empty() {
                    db.execute(
                        "INSERT INTO exploration_experiment_homes(experiment,space) VALUES(?1,?2)",
                        params![target, space],
                    )?;
                }
                (target, 1, "start")
            }
            Self::UpdateExperiment {
                experiment,
                revision,
                title,
                format,
                entry,
                files,
                workspace,
                ..
            } => {
                advance(db, space, experiment, *revision)?;
                let kind = format.validate(entry)?;
                let manifest = material::manifest(entry, files, workspace)?;
                db.execute("INSERT INTO exploration_workspaces(experiment,revision,format,title,entry,source,updated,manifest)
                    VALUES(?1,?2,?3,?4,?5,?6,?7,?8)
                    ON CONFLICT(experiment) DO UPDATE SET revision=excluded.revision, format=excluded.format,
                    title=excluded.title,entry=excluded.entry,source=excluded.source,updated=excluded.updated,manifest=excluded.manifest",
                    params![experiment,revision+1,kind,checked_title(title)?,entry,source,stamp,manifest])?;
                material::save_workspace(db, experiment, files, workspace)?;
                (experiment.as_str(), revision + 1, "update")
            }
            Self::ExtractArtifact {
                experiment,
                revision,
                ..
            } => {
                advance(db, space, experiment, *revision)?;
                // Each explicit extraction is a permanent original. It cannot
                // displace another snapshot already selected for a Change.
                let work = format!("work-{target}");
                let inserted=db.execute("INSERT INTO exploration_works(id,experiment,format)
                    SELECT ?1,experiment,format FROM exploration_workspaces WHERE experiment=?2 AND revision=?3",
                    params![work,experiment,revision])?;
                if inserted != 1 {
                    return Err("No new workspace content to extract".into());
                }
                db.execute("INSERT INTO exploration_editions(id,artifact,number,title,entry,source,created,manifest,finalized)
                    SELECT ?1,?2,1,title,entry,?3,?4,manifest,1 FROM exploration_workspaces WHERE experiment=?5",
                    params![target,work,source,stamp,experiment])?;
                db.execute(
                    "INSERT INTO exploration_files(version,workspace,ordinal,path,encoding,digest)
                    SELECT ?1,0,ordinal,path,encoding,digest FROM exploration_workspace_files
                    WHERE experiment=?2 AND NOT workspace",
                    params![target, experiment],
                )?;
                material::check(db, experiment, target)?;
                retain(db, space, experiment, target)?;
                (experiment.as_str(), revision + 1, "extract")
            }
            Self::FinishExperiment {
                experiment,
                revision,
                keep,
                ..
            } => {
                advance(db, space, experiment, *revision)?;
                let mut seen = std::collections::BTreeSet::new();
                for id in keep {
                    if !seen.insert(id) {
                        return Err("Duplicate version in retention list".into());
                    }
                    retain(db, space, experiment, id)?;
                }
                material::finish(db, experiment, stamp)?;
                db.execute(
                    "DELETE FROM exploration_workspaces WHERE experiment=?1",
                    [experiment],
                )?;
                db.execute(
                    "UPDATE exploration_experiments SET finished=?1 WHERE id=?2",
                    params![stamp, experiment],
                )?;
                (experiment.as_str(), revision + 1, "finish")
            }
        };
        db.execute("INSERT INTO exploration_steps(experiment,revision,action,result,source,recorder,citation,quote,created)
            VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)",
            params![experiment,revision,action,target,source,recorder,citation,self.quote(),stamp])?;
        db.execute("INSERT INTO exploration_activity(session,space,kind,event,created)
            SELECT ?1,l.space,'experiment',?2,?3 FROM exploration_experiment_homes l JOIN exploration_spaces s ON s.id=l.space
             WHERE l.experiment=?2 AND NOT s.archived", params![source.unwrap_or(""),experiment,stamp])?;
        Ok(())
    }
}

impl Format {
    fn validate(&self, entry: &str) -> Result<&'static str> {
        let lower = entry.to_ascii_lowercase();
        match self {
            Self::Web if lower.ends_with(".html") || lower.ends_with(".htm") => Ok("web"),
            Self::Document if lower.ends_with(".md") => Ok("document"),
            _ => Err("The material entry does not match its format".into()),
        }
    }
}

fn checked_title(value: &str) -> Result<&str> {
    let value = value.trim();
    if value.is_empty() || value.chars().count() > 120 || value.chars().any(char::is_control) {
        return Err("Invalid experiment or artifact title".into());
    }
    Ok(value)
}

fn advance(db: &Connection, space: &str, id: &str, revision: i64) -> Result<()> {
    if db.execute("UPDATE exploration_experiments SET revision=revision+1 WHERE id=?1 AND (?2='' OR EXISTS(SELECT 1 FROM exploration_experiment_homes WHERE experiment=?1 AND space=?2)) AND revision=?3 AND finished IS NULL",
        params![id,space,revision])?!=1{
        return Err("The experiment changed, is closed or is no longer linked to that space".into())
    }
    Ok(())
}

fn retain(db: &Connection, space: &str, experiment: &str, version: &str) -> Result<String> {
    let artifact = db
        .query_row(
            "SELECT w.id FROM exploration_editions e JOIN exploration_works w ON w.id=e.artifact
        WHERE e.id=?1 AND w.experiment=?2 AND released IS NULL",
            params![version, experiment],
            |r| r.get::<_, String>(0),
        )
        .optional()?
        .ok_or("Unknown or released artifact version")?;
    db.execute(
        "INSERT INTO exploration_holds(version,owner) VALUES(?1,?2) ON CONFLICT DO NOTHING",
        params![
            version,
            if space.is_empty() {
                format!("experiment:{experiment}")
            } else {
                format!("space:{space}")
            }
        ],
    )?;
    Ok(artifact)
}

/// Retain only the immutable publication. The editor workspace belongs to the experiment.
pub(crate) fn hold_original(
    db: &Connection,
    space: &str,
    version: &str,
    manifest: &str,
    owner: &str,
) -> Result<()> {
    publication(db, space, version, manifest, Some(owner))?;
    db.execute(
        "INSERT INTO exploration_holds(version,owner) VALUES(?1,?2) ON CONFLICT DO NOTHING",
        params![version, owner],
    )?;
    Ok(())
}

pub(crate) fn publication(
    db: &Connection,
    space: &str,
    version: &str,
    manifest: &str,
    owner: Option<&str>,
) -> Result<serde_json::Value> {
    let (entry,finalized):(String,bool)=db.query_row(
        "SELECT e.entry,e.finalized FROM exploration_editions e JOIN exploration_works w ON w.id=e.artifact
         JOIN exploration_experiments x ON x.id=w.experiment
         WHERE (?1='' OR x.origin_space=?1 OR EXISTS(SELECT 1 FROM exploration_experiment_homes WHERE experiment=x.id AND space=?1)
                OR EXISTS(SELECT 1 FROM exploration_holds WHERE version=e.id AND owner=?4))
              AND e.id=?2 AND e.manifest=?3 AND e.released IS NULL",
        params![space,version,manifest,owner],|r|Ok((r.get(0)?,r.get(1)?)))
        .optional()?.ok_or("The selected original is missing or changed")?;
    if !finalized
        && !db.query_row(
            "SELECT EXISTS(SELECT 1 FROM exploration_holds WHERE version=?1 AND owner=?2)",
            params![version, owner],
            |r| r.get::<_, bool>(0),
        )?
    {
        return Err("Review the current final version before adopting it".into());
    }
    let (files, _) = material::load(db, version, &entry, manifest)?;
    Ok(serde_json::json!({"version":version,"manifest":manifest,"entry":entry,"files":files}))
}

pub(crate) fn release_owner(db: &Connection, owner: &str) -> Result<()> {
    db.execute("DELETE FROM exploration_holds WHERE owner=?1", [owner])?;
    Ok(())
}
