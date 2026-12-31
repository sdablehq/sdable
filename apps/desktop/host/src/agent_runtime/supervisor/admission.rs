use super::registry::Publication;
use super::*;

#[derive(Clone)]
pub(crate) struct Admission {
    publication: Publication,
    pub(super) valid: Arc<AtomicBool>,
    pub(super) dispatched: Arc<AtomicBool>,
    cancelled: Option<Arc<AtomicBool>>,
}

impl Admission {
    pub(super) fn new(publication: Publication) -> Self {
        Self {
            publication,
            valid: Arc::new(AtomicBool::new(true)),
            dispatched: Arc::new(AtomicBool::new(false)),
            cancelled: None,
        }
    }
    pub(in crate::agent_runtime) fn with_cancellation(
        mut self,
        cancelled: Arc<AtomicBool>,
    ) -> Self {
        self.cancelled = Some(cancelled);
        self
    }
    pub(in crate::agent_runtime) fn retire(&self) {
        self.valid.store(false, Ordering::Release);
    }

    pub(in crate::agent_runtime) fn is_current(&self) -> bool {
        self.valid.load(Ordering::Acquire)
            && self.publication.is_current()
            && !self
                .cancelled
                .as_ref()
                .is_some_and(|flag| flag.load(Ordering::Acquire))
    }
    pub(in crate::agent_runtime) fn check(&self) -> Result<(), ErrorInput> {
        if !self.is_current() {
            return Err("Agent driver or Turn retired before dispatch".into());
        }
        Ok(())
    }
}

// The request retains its original admission even when Rework replaces the
// prompt material. Protocols check it again under the writer lock.
pub(super) struct BoundPrompt<'a> {
    pub(super) prompt: &'a dyn AcpPrompt,
    pub(super) admission: &'a Admission,
}

impl AcpPrompt for BoundPrompt<'_> {
    fn admission(&self) -> Option<&Admission> {
        Some(self.admission)
    }
    fn notifications(&self) -> Option<&notifications::Source> {
        self.prompt.notifications()
    }
    fn output_schema(&self) -> Option<&Value> {
        self.prompt.output_schema()
    }
    fn text_blocks(&self) -> Result<Vec<Value>, ErrorInput> {
        self.prompt.text_blocks()
    }
    fn content_blocks(
        &self,
        provider: AcpProviderId,
        images: &[String],
        image_offsets: &[usize],
    ) -> Result<Vec<Value>, ErrorInput> {
        self.prompt.content_blocks(provider, images, image_offsets)
    }
    fn requires_supplement(&self) -> bool {
        self.prompt.requires_supplement()
    }
    fn supplement_meta(&self) -> Option<Value> {
        self.prompt.supplement_meta()
    }
}
