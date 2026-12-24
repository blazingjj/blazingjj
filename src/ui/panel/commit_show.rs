/*! What 'jj show' says about a change, as a details panel shows it.
 */

use super::output_cache::OutputKey;
use super::output_cache::OutputRequest;
use super::output_panel::OutputPanel;
use crate::app::TabId;
use crate::background_tasks::TaskOutput;
use crate::background_tasks::TaskSlot;
use crate::commander::cancel::CancelToken;
use crate::commander::ids::ChangeId;
use crate::commander::ids::CommitId;
use crate::commander::log::Revision;
use crate::commander::new_commander;
use crate::env::DiffFormat;

/// A details panel showing what 'jj show' says about a change.
pub type CommitShowPanel = OutputPanel<CommitShowKey>;

/// What identifies a [`Revision`] across re-renders: its change id while the
/// change has only one commit, and its commit id while it is divergent,
/// since a divergent change id names more than one commit.
#[derive(PartialEq, Eq, Hash, Clone, Debug)]
pub enum RevisionIdentity {
    Change(ChangeId),
    Commit(CommitId),
}

impl From<&Revision> for RevisionIdentity {
    fn from(revision: &Revision) -> Self {
        if revision.divergent {
            Self::Commit(revision.commit_id.clone())
        } else {
            Self::Change(revision.change_id.clone())
        }
    }
}

/// The change and formatting a 'jj show' output belongs to
#[derive(PartialEq, Eq, Hash, Clone, Debug)]
pub struct CommitShowKey {
    /// Commit id of shown change
    id: Revision,
    /// Formatting used to render change
    format: DiffFormat,
}

impl OutputKey for CommitShowKey {
    type Subject = Revision;
    type Identity = RevisionIdentity;

    const COMMAND: &'static str = "jj show";

    fn new(id: Revision, format: DiffFormat) -> Self {
        Self { id, format }
    }

    fn format(&self) -> &DiffFormat {
        &self.format
    }

    fn identity(&self) -> RevisionIdentity {
        RevisionIdentity::from(&self.id)
    }

    fn render_width(&self, panel_width: usize) -> usize {
        self.format.render_width(panel_width)
    }

    fn run(&self, width: usize, cancel: &CancelToken) -> TaskOutput {
        let mut commander = new_commander();
        commander.limit_width(width);
        Ok(commander
            .build_jj_commit_show(&self.id.commit_id, &self.format, true)
            .color()
            .run_cancellable(cancel)?)
    }

    fn slot(owner: TabId, request: OutputRequest<Self>) -> TaskSlot {
        TaskSlot::CommitShow(owner, request)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn revision(change_id: &str, commit_id: &str, divergent: bool) -> Revision {
        Revision {
            change_id: ChangeId(change_id.to_owned()),
            commit_id: CommitId(commit_id.to_owned()),
            divergent,
            immutable: false,
            local_bookmarks: Vec::new(),
        }
    }

    #[test]
    fn a_rewritten_change_stands_in_for_itself() {
        let old = CommitShowKey::new(revision("change", "old", false), DiffFormat::ColorWords);
        let new = CommitShowKey::new(revision("change", "new", false), DiffFormat::ColorWords);

        assert_ne!(old, new);
        assert_eq!(old.identity(), new.identity());
    }

    #[test]
    fn a_divergent_commit_stands_in_for_itself_in_another_format() {
        let color_words =
            CommitShowKey::new(revision("change", "commit", true), DiffFormat::ColorWords);
        let git = CommitShowKey::new(revision("change", "commit", true), DiffFormat::Git);

        assert_ne!(color_words, git);
        assert_eq!(color_words.identity(), git.identity());
    }

    #[test]
    fn divergent_siblings_have_different_identities() {
        let first = CommitShowKey::new(revision("change", "first", true), DiffFormat::ColorWords);
        let second = CommitShowKey::new(revision("change", "second", true), DiffFormat::ColorWords);

        assert_ne!(first.identity(), second.identity());
    }
}
