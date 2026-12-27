//! What takes its time at Apple: requests that arrive late, and reads that show how things were.

use serde_json::Value;

use super::store::Store;
use super::{Fake, Refusal};

impl Fake {
    /// Lets everything arrive that is still on its way.
    pub fn settle(&self) {
        while !self.late.borrow().is_empty() {
            self.arrive();
        }
    }

    /// A read, perhaps of how things were.
    pub(super) fn read(&self, path: &str) -> Result<(u16, Value), Refusal> {
        let Some((left, old)) = self.before.take().filter(|b| b.0 > 0) else {
            return self.handle("GET", path, &Value::Null);
        };
        let now = self.store.replace(old);
        let answer = self.handle("GET", path, &Value::Null);
        self.before.replace(Some((left - 1, self.store.replace(now))));
        answer
    }

    pub(super) fn write(&self, method: &str, path: &str, body: &Value) -> Result<(u16, Value), Refusal> {
        let before = (self.stale > 0).then(|| (self.stale, self.store.borrow().clone()));
        let answer = self.handle(method, path, body)?;
        self.before.replace(before);
        Ok(answer)
    }

    /// Lets those arrive whose time has come.
    pub(super) fn arrive(&self) {
        let mut late = self.late.take();
        late.iter_mut().for_each(|l| l.0 = l.0.saturating_sub(1));
        let (now, later) = late.into_iter().partition(|l| l.0 == 0);
        self.late.replace(later);
        let now: Vec<(u32, String, String, Value)> = now;
        for (_, method, path, body) in now {
            // Nobody hears the answer.
            let _ = self.write(&method, &path, &body);
        }
    }

    /// The next reads see everything as it was in this store.
    pub fn look_back(&self, to: &Store, reads: u32) {
        self.before.replace(Some((reads, to.clone())));
    }
}
