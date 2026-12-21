//! Upload queue: per-file progress, resume, and the saved/sending/failed chip state.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UploadState {
    Saved,
    Sending,
    Failed,
    Done,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Upload {
    pub id: u32,
    pub name: String,
    pub total: u64,
    pub sent: u64,
    pub state: UploadState,
    pub tries: u8,
}

impl Upload {
    /// Percent 0..=100.
    #[must_use]
    pub fn percent(&self) -> u8 {
        if self.total == 0 {
            return 0;
        }
        u8::try_from((self.sent.min(self.total) * 100) / self.total).unwrap_or(100)
    }
}

#[derive(Debug, Default)]
pub struct UploadQueue {
    items: Vec<Upload>,
    next: u32,
}

impl UploadQueue {
    pub const MAX_TRIES: u8 = 5;

    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
    pub fn push(&mut self, name: &str, total: u64) -> u32 {
        self.next += 1;
        self.items.push(Upload {
            id: self.next,
            name: name.to_owned(),
            total,
            sent: 0,
            state: UploadState::Saved,
            tries: 0,
        });
        self.next
    }
    /// Next item to send (Saved first, then Failed under the retry cap).
    #[must_use]
    pub fn next_to_send(&self) -> Option<u32> {
        self.items
            .iter()
            .find(|u| u.state == UploadState::Saved)
            .or_else(|| {
                self.items
                    .iter()
                    .find(|u| u.state == UploadState::Failed && u.tries < Self::MAX_TRIES)
            })
            .map(|u| u.id)
    }
    fn get(&mut self, id: u32) -> Option<&mut Upload> {
        self.items.iter_mut().find(|u| u.id == id)
    }
    pub fn start(&mut self, id: u32) {
        if let Some(u) = self.get(id) {
            u.state = UploadState::Sending;
            u.tries += 1;
        }
    }
    /// Record progress (resume offset is kept on failure).
    pub fn progress(&mut self, id: u32, sent: u64) {
        if let Some(u) = self.get(id) {
            u.sent = sent.min(u.total);
        }
    }
    pub fn finish(&mut self, id: u32) {
        if let Some(u) = self.get(id) {
            u.sent = u.total;
            u.state = UploadState::Done;
        }
    }
    pub fn fail(&mut self, id: u32) {
        if let Some(u) = self.get(id) {
            u.state = UploadState::Failed;
        }
    }
    /// Manual "retry" resets the try counter.
    pub fn retry(&mut self, id: u32) {
        if let Some(u) = self.get(id) {
            u.tries = 0;
            u.state = UploadState::Saved;
        }
    }
    #[must_use]
    pub fn items(&self) -> &[Upload] {
        &self.items
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn flow_with_resume() {
        let mut q = UploadQueue::new();
        let a = q.push("a.jpg", 200);
        assert_eq!(q.next_to_send(), Some(a));
        q.start(a);
        q.progress(a, 50);
        q.fail(a);
        assert_eq!(q.items()[0].percent(), 25);
        assert_eq!(q.items()[0].sent, 50);
        assert_eq!(q.next_to_send(), Some(a));
        q.start(a);
        q.finish(a);
        assert_eq!(q.items()[0].state, UploadState::Done);
        assert_eq!(q.next_to_send(), None);
    }
    #[test]
    fn retry_cap() {
        let mut q = UploadQueue::new();
        let a = q.push("a", 10);
        for _ in 0..UploadQueue::MAX_TRIES {
            q.start(a);
            q.fail(a);
        }
        assert_eq!(q.next_to_send(), None);
        q.retry(a);
        assert_eq!(q.next_to_send(), Some(a));
    }
}
