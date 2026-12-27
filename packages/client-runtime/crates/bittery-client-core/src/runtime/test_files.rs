//! The files of a person and the storage they are sent to, for tests.
use super::test_server::{Step, Steps};
use super::*;
use async_trait::async_trait;
use std::collections::BTreeMap;

/// A file that the person chose.
struct Chosen(Vec<u8>);

pub(super) fn chosen(content: &[u8]) -> Option<RequestFile> {
    Some(RequestFile::Source(Box::new(Chosen(content.to_vec()))))
}

#[async_trait]
impl FileSource for Chosen {
    async fn read(&mut self, max_bytes: usize) -> Result<Zeroizing<Vec<u8>>, RuntimeError> {
        let rest = self.0.split_off(max_bytes.min(self.0.len()));
        Ok(Zeroizing::new(std::mem::replace(&mut self.0, rest)))
    }
}

/// Where a download goes. Every copy looks at the same file.
#[derive(Clone, Default)]
pub(super) struct Saved(Arc<Mutex<SavedFile>>);

#[derive(Default)]
struct SavedFile {
    written: Vec<u8>,
    is_finished: bool,
    targets: usize,
}

impl Saved {
    pub(super) fn target(&self) -> Option<RequestFile> {
        self.0.lock().unwrap().targets += 1;
        Some(RequestFile::Target(Box::new(SavedTarget(self.clone()))))
    }

    /// The file, once the person has it.
    pub(super) fn file(&self) -> Option<Vec<u8>> {
        let saved = self.0.lock().unwrap();
        saved.is_finished.then(|| saved.written.clone())
    }

    /// Nothing is left of a download that did not come to its end.
    pub(super) fn is_discarded(&self) -> bool {
        let saved = self.0.lock().unwrap();
        saved.targets == 0 && saved.written.is_empty() && !saved.is_finished
    }
}

struct SavedTarget(Saved);

impl Drop for SavedTarget {
    fn drop(&mut self) {
        let mut saved = self.0 .0.lock().unwrap();
        saved.targets -= 1;
        if !saved.is_finished {
            saved.written.clear();
        }
    }
}

#[async_trait]
impl FileTarget for SavedTarget {
    async fn write(&mut self, bytes: &[u8]) -> Result<(), RuntimeError> {
        self.0 .0.lock().unwrap().written.extend(bytes);
        Ok(())
    }

    fn finish(self: Box<Self>) -> Result<(), RuntimeError> {
        self.0 .0.lock().unwrap().is_finished = true;
        Ok(())
    }
}

/// What the storage does with an upload.
#[derive(Clone, Default)]
pub(super) enum Answer {
    #[default]
    Stores,
    /// It has the file, and nobody hears of it.
    IsNotHeard,
    Refuses,
}

type Meanwhile = Box<dyn Fn() + Send + Sync>;

/// The storage for encrypted content.
#[derive(Default)]
pub(super) struct Objects {
    pub(super) stored: Mutex<BTreeMap<String, Vec<u8>>>,
    pub(super) uploads: std::sync::atomic::AtomicUsize,
    /// Each address of a download counts once, as if the line was so slow that it is over afterwards.
    pub(super) used: Mutex<std::collections::HashSet<String>>,
    /// Uploads and downloads that are on their way now.
    pub(super) running: std::sync::atomic::AtomicUsize,
    pub(super) answer: Mutex<Answer>,
    /// Happens somewhere else while an upload arrives.
    pub(super) meanwhile: Mutex<Option<Meanwhile>>,
    /// The end of an upload and every part of a download wait for one of these.
    pub(super) gate: Option<Arc<tokio::sync::Semaphore>>,
    pub(super) steps: Option<Arc<Steps>>,
}

impl Objects {
    pub(super) fn holding(attachment_id: &str, content: Vec<u8>) -> Arc<Self> {
        let objects = Self::default();
        let mut stored = objects.stored.lock().unwrap();
        stored.insert(attachment_id.into(), content);
        drop(stored);
        Arc::new(objects)
    }

    pub(super) fn waiting(gate: &Arc<tokio::sync::Semaphore>) -> Arc<Self> {
        Arc::new(Self {
            gate: Some(Arc::clone(gate)),
            ..Self::default()
        })
    }

    async fn pass(&self) {
        if let Some(gate) = &self.gate {
            gate.acquire().await.unwrap().forget();
        }
        if let Some(steps) = &self.steps {
            steps.pass(Step::Network).await;
        }
    }
}

struct Transfer {
    objects: Arc<Objects>,
    attachment_id: String,
    content: Vec<u8>,
}

impl Transfer {
    fn new(objects: Arc<Objects>, attachment_id: &str, content: Vec<u8>) -> Self {
        objects.running.fetch_add(1, Ordering::SeqCst);
        Self {
            objects,
            attachment_id: attachment_id.into(),
            content,
        }
    }
}

impl Drop for Transfer {
    fn drop(&mut self) {
        self.objects.running.fetch_sub(1, Ordering::SeqCst);
    }
}

#[async_trait]
impl ObjectStorage for Arc<Objects> {
    async fn download(
        &self,
        url: &str,
        _: Option<crate::TlsPin>,
    ) -> Result<Box<dyn ObjectDownload>, TransferFailed> {
        self.pass().await;
        if !self.used.lock().unwrap().insert(url.into()) {
            return Err(TransferFailed::Unavailable);
        }
        let stored = self.stored.lock().unwrap().clone();
        let mut asked = stored.iter();
        let asked = asked.find(|(id, _)| url.contains(id.as_str()));
        let (id, content) = asked.ok_or(TransferFailed::Unavailable)?;
        let content = content.clone();
        Ok(Box::new(Transfer::new(Arc::clone(self), id, content)))
    }

    async fn upload(
        &self,
        url: &str,
        _: Option<crate::TlsPin>,
    ) -> Result<Box<dyn ObjectUpload>, TransferFailed> {
        self.uploads.fetch_add(1, Ordering::SeqCst);
        if let Some(meanwhile) = &*self.meanwhile.lock().unwrap() {
            meanwhile();
        }
        let (_, attachment_id) = url.rsplit_once('/').unwrap();
        let transfer = Transfer::new(Arc::clone(self), attachment_id, Vec::new());
        Ok(Box::new(transfer))
    }
}

#[async_trait]
impl ObjectDownload for Transfer {
    async fn next_chunk(&mut self) -> Result<Option<Vec<u8>>, TransferFailed> {
        self.objects.pass().await;
        let rest = self.content.split_off(self.content.len().min(64));
        let chunk = std::mem::replace(&mut self.content, rest);
        Ok(Some(chunk).filter(|chunk| !chunk.is_empty()))
    }
}

#[async_trait]
impl ObjectUpload for Transfer {
    async fn write(&mut self, bytes: &[u8]) -> Result<(), TransferFailed> {
        if let Some(steps) = &self.objects.steps {
            steps.pass(Step::Network).await;
        }
        self.content.extend(bytes);
        Ok(())
    }

    async fn finish(&mut self) -> Result<ObjectUploadOutcome, TransferFailed> {
        self.objects.pass().await;
        let answer = self.objects.answer.lock().unwrap().clone();
        if matches!(answer, Answer::Stores | Answer::IsNotHeard) {
            let mut stored = self.objects.stored.lock().unwrap();
            stored.insert(self.attachment_id.clone(), self.content.clone());
        }
        match answer {
            Answer::Stores => Ok(ObjectUploadOutcome::Uploaded),
            Answer::IsNotHeard => Ok(ObjectUploadOutcome::Unanswered),
            Answer::Refuses => Err(TransferFailed::Unavailable),
        }
    }
}
