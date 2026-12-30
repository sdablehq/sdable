use super::*;
use crate::agent_runtime::steering::SteeringBoundary;

type Identity = (String, String, String);
#[derive(Default)]
pub(super) struct Cuts(Mutex<BTreeMap<Identity, mpsc::Sender<Resume>>>);

pub(in crate::agent_runtime) struct PendingCut<'a> {
    cuts: &'a Cuts,
    id: Identity,
    arrived: mpsc::Receiver<Resume>,
}

impl Drop for PendingCut<'_> {
    fn drop(&mut self) {
        if let Ok(mut cuts) = self.cuts.0.lock() {
            cuts.remove(&self.id);
        }
    }
}

impl PendingCut<'_> {
    pub(in crate::agent_runtime) fn wait(self) -> Result<Resume, ErrorInput> {
        self.arrived
            .recv_timeout(STEER_TIMEOUT)
            .map_err(|_| "Cursor SDK did not establish the original output boundary".into())
    }
}

pub(in crate::agent_runtime) struct Resume(mpsc::Sender<()>);

impl SteeringBoundary for Resume {
    fn release(self: Box<Self>, _: bool) -> Result<(), ErrorInput> {
        self.0
            .send(())
            .map_err(|_| "Cursor SDK stream ended before steering settlement".into())
    }
}

impl CursorSdkHost {
    pub(in crate::agent_runtime) fn expect_cut(
        &self,
        session: &str,
        run: &str,
        claim: &str,
    ) -> Result<PendingCut<'_>, ErrorInput> {
        let (ready, arrived) = mpsc::channel();
        let id = (session.to_owned(), run.to_owned(), claim.to_owned());
        let mut cuts = self
            .cuts
            .0
            .lock()
            .map_err(|_| "Cursor SDK steering lock poisoned")?;
        let std::collections::btree_map::Entry::Vacant(slot) = cuts.entry(id.clone()) else {
            return Err("Cursor SDK steering claim already in use".into());
        };
        slot.insert(ready);
        Ok(PendingCut {
            cuts: &self.cuts,
            id,
            arrived,
        })
    }

    pub(super) fn capture_cut(
        &self,
        session: &str,
        run: &str,
        event: &Value,
    ) -> Result<Option<mpsc::Receiver<()>>, ErrorInput> {
        let Some(claim) = event["claimId"].as_str() else {
            return Ok(None);
        };
        let id = (session.to_owned(), run.to_owned(), claim.to_owned());
        let ready = self
            .cuts
            .0
            .lock()
            .map_err(|_| "Cursor SDK steering lock poisoned")?
            .remove(&id);
        let (resume, released) = mpsc::channel();
        Ok(ready
            .filter(|sender| sender.send(Resume(resume)).is_ok())
            .map(|_| released))
    }
}
