//! A notice revision prevents a delayed success dismissal from hiding a newer error.
#[derive(Default)]
pub struct Notice {
    pub text: String,
    pub error: bool,
    revision: u64,
}

impl Notice {
    pub fn new(text: String, error: bool) -> Self {
        Self {
            text,
            error,
            revision: 0,
        }
    }

    pub fn set(&mut self, text: impl Into<String>, error: bool) {
        self.revision = self.revision.wrapping_add(1);
        self.text = text.into();
        self.error = error;
    }

    pub fn clear(&mut self) {
        self.set("", false);
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn dismiss(&mut self, revision: u64) {
        if self.revision == revision && !self.error {
            self.clear();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn current_success_is_dismissed() {
        let mut notice = Notice::default();
        notice.set("Settings saved", false);
        notice.dismiss(notice.revision());
        assert!(notice.text.is_empty());
    }

    #[test]
    fn older_timer_cannot_clear_newer_success_or_error() {
        let mut notice = Notice::default();
        notice.set("Saved", false);
        let older = notice.revision();
        notice.set("Saved again", false);
        notice.dismiss(older);
        assert_eq!(notice.text, "Saved again");
        notice.set("Disk full", true);
        notice.dismiss(older);
        notice.dismiss(notice.revision());
        assert!(notice.error);
        assert_eq!(notice.text, "Disk full");
    }
}
