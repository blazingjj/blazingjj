/*!
[Commander] member functions related to jj diff.

This module has features to parse the diff output.
It is mostly used in the [files tab][crate::ui::tab::files] module.
*/
use anyhow::Context;
use anyhow::Result;
use serde::Deserialize;
use tracing::instrument;

use crate::commander::CommandError;
use crate::commander::Commander;
use crate::commander::JjCommand;
use crate::commander::ids::CommitId;
use crate::commander::log::Revision;
use crate::env::DiffFormat;
use crate::theme::Role;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct File {
    pub line: String,
    pub path: Option<String>,
    pub diff_type: Option<DiffType>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum DiffType {
    Added,
    Modified,
    Deleted,
    Renamed,
    Copied,
}

/// A conflicted file as [CONFLICTS_TEMPLATE] describes it. The field name is
/// the one the template writes.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Conflict {
    pub path: String,
}

impl DiffType {
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "A" => Some(DiffType::Added),
            "M" => Some(DiffType::Modified),
            "D" => Some(DiffType::Deleted),
            "R" => Some(DiffType::Renamed),
            "C" => Some(DiffType::Copied),
            _ => None,
        }
    }

    /// What a file changed this way is drawn in.
    pub fn role(&self) -> Role {
        match self {
            DiffType::Added => Role::FileAdded,
            DiffType::Modified => Role::FileModified,
            DiffType::Renamed => Role::FileRenamed,
            DiffType::Copied => Role::FileCopied,
            DiffType::Deleted => Role::FileDeleted,
        }
    }
}

/// Template writing a conflicted file as a JSON object, one per line.
///
/// Paths are formatted for display, as [FILES_TEMPLATE] does, so that the
/// two lists name the same file the same way.
const CONFLICTS_TEMPLATE: &str = r#"
    self.conflicted_files().map(|entry|
        '{"path":' ++ entry.path().display().escape_json() ++ '}' ++ "\n"
    ).join("")
"#;

/// Template writing a changed file as a JSON object, one per line.
///
/// `map()` joins what it renders with a space, so the newline that makes
/// this JSONL has to go inside the closure.
///
/// Paths are formatted for display, which is what makes them relative to
/// the working directory, the way `file:` filesets read them back.
const FILES_TEMPLATE: &str = r#"
    self.diff().files().map(|entry|
        '{"status":' ++ entry.status_char().escape_json()
        ++ ',"display_path":' ++ entry.display_diff_path().escape_json()
        ++ ',"path":' ++ entry.path().display().escape_json()
        ++ '}' ++ "\n"
    ).join("")
"#;

/// A changed file as [FILES_TEMPLATE] describes it. The field names are the
/// ones the template writes.
#[derive(Deserialize)]
struct FileRecord {
    /// Single-character status: one of `AMDRC`
    status: String,
    /// Path as the files list shows it, with a rename spelled out as
    /// `dir/{old => new}`
    display_path: String,
    /// Path to act on, which for a rename or a copy is the new one
    path: String,
}

/// Parse the [Conflict] one line of [CONFLICTS_TEMPLATE] output describes.
fn parse_conflict(line: &str) -> Option<Conflict> {
    serde_json::from_str(line).ok()
}

/// Parse the [File] one line of [FILES_TEMPLATE] output describes.
///
/// jj writes an error into the object it cannot render, as it does for a
/// path that is not valid UTF-8. There is nothing to act on then, so the
/// line is left to be shown as it came.
fn parse_file(line: &str) -> File {
    match serde_json::from_str::<FileRecord>(line) {
        Ok(record) => File {
            line: format!("{} {}", record.status, record.display_path),
            diff_type: DiffType::parse(&record.status),
            path: Some(record.path),
        },
        Err(_) => File {
            line: line.to_owned(),
            diff_type: None,
            path: None,
        },
    }
}

impl Commander {
    /// Get list of changes files in a change. Parses the output.
    /// Leaves the working copy alone.
    /// Maps to `jj log -r <revision> --ignore-working-copy` with [FILES_TEMPLATE]
    #[instrument(level = "trace", skip(self))]
    pub fn get_files(&self, revision: &Revision) -> Result<Vec<File>, CommandError> {
        Ok(self
            .jj([
                "log",
                "--no-graph",
                "-T",
                FILES_TEMPLATE,
                "-r",
                revision.commit_id.as_str(),
            ])
            .ignore_working_copy()
            .run()?
            .lines()
            .map(parse_file)
            .collect())
    }

    /// Get list of conflicted files in a change. Parses the output.
    /// Leaves the working copy alone.
    /// Maps to `jj log -r <revision> --ignore-working-copy` with
    /// [CONFLICTS_TEMPLATE]
    #[instrument(level = "trace", skip(self))]
    pub fn get_conflicts(&self, commit_id: &CommitId) -> Result<Vec<Conflict>> {
        Ok(self
            .jj([
                "log",
                "--no-graph",
                "-T",
                CONFLICTS_TEMPLATE,
                "-r",
                commit_id.as_str(),
            ])
            .ignore_working_copy()
            .run()
            .context("Failed getting conflicts")?
            .lines()
            .filter_map(parse_conflict)
            .collect())
    }

    /// Create the JjCommand for the diff of a file in a change.
    /// Maps to `jj diff -r <revision> <path>`
    ///
    /// Returns None for a file that has no path to diff.
    #[instrument(level = "trace", skip(self))]
    pub fn build_file_diff(
        &self,
        revision: &Revision,
        current_file: &File,
        diff_format: &DiffFormat,
        ignore_working_copy: bool,
    ) -> Option<JjCommand> {
        let path = current_file.path.as_deref()?;

        let fileset = Self::get_file_revset(path);
        let args = vec!["diff", "-r", revision.commit_id.as_str(), &fileset];

        let mut command = self.jj_diff(args, diff_format).color();
        if ignore_working_copy {
            command = command.ignore_working_copy();
        }

        Some(command)
    }

    #[instrument(level = "trace", skip(self))]
    pub fn untrack_file(&self, current_file: &File) -> Result<Option<String>, CommandError> {
        let Some(path) = current_file.path.as_deref() else {
            return Ok(None);
        };

        let fileset = Self::get_file_revset(path);
        Ok(Some(self.jj(["file", "untrack", &fileset]).run()?))
    }

    #[instrument(level = "trace", skip(self))]
    pub fn restore_file(&self, current_file: &File) -> Result<Option<String>, CommandError> {
        let Some(path) = current_file.path.as_deref() else {
            return Ok(None);
        };

        let fileset = Self::get_file_revset(path);
        Ok(Some(self.jj(["restore", &fileset]).run()?))
    }

    fn get_file_revset(path: &str) -> String {
        format!(
            "file:\"{}\"",
            path.replace("\\", "\\\\").replace('"', "\\\"")
        )
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use insta::assert_debug_snapshot;

    use super::*;
    use crate::commander::cancel::CancelToken;
    use crate::commander::revset::Revset;
    use crate::commander::tests::TestRepo;
    use crate::commander::tests::pager;

    /// Run the diff of a file to completion, the way a task does
    fn run_file_diff(
        commander: &Commander,
        revision: &Revision,
        current_file: &File,
        diff_format: &DiffFormat,
        ignore_working_copy: bool,
    ) -> Result<Option<String>, CommandError> {
        commander
            .build_file_diff(revision, current_file, diff_format, ignore_working_copy)
            .map(|command| command.run_cancellable(&CancelToken::new()))
            .transpose()
    }

    #[test]
    fn every_status_jj_lists_has_a_diff_type() {
        assert_eq!(DiffType::parse("A"), Some(DiffType::Added));
        assert_eq!(DiffType::parse("M"), Some(DiffType::Modified));
        assert_eq!(DiffType::parse("D"), Some(DiffType::Deleted));
        assert_eq!(DiffType::parse("R"), Some(DiffType::Renamed));
        assert_eq!(DiffType::parse("C"), Some(DiffType::Copied));
        assert_eq!(DiffType::parse("?"), None);
    }

    #[test]
    fn parse_file_reads_a_changed_file() {
        assert_eq!(
            parse_file(r#"{"status":"M","display_path":"src/main.rs","path":"src/main.rs"}"#),
            File {
                line: "M src/main.rs".to_owned(),
                path: Some("src/main.rs".to_owned()),
                diff_type: Some(DiffType::Modified),
            }
        );
    }

    /// The line spells the rename out the way jj does, while the path is the
    /// new name on its own, ready to act on.
    #[test]
    fn parse_file_reads_a_rename() {
        assert_eq!(
            parse_file(
                r#"{"status":"R","display_path":"dir/{a.txt => b.txt}","path":"dir/b.txt"}"#
            ),
            File {
                line: "R dir/{a.txt => b.txt}".to_owned(),
                path: Some("dir/b.txt".to_owned()),
                diff_type: Some(DiffType::Renamed),
            }
        );
    }

    /// A path may hold anything a JSON string can, delimiters included.
    #[test]
    fn parse_file_reads_a_path_that_needed_escaping() {
        assert_eq!(
            parse_file(r#"{"status":"A","display_path":"a\"b\n{c}","path":"a\"b\n{c}"}"#),
            File {
                line: "A a\"b\n{c}".to_owned(),
                path: Some("a\"b\n{c}".to_owned()),
                diff_type: Some(DiffType::Added),
            }
        );
    }

    #[test]
    fn parse_file_leaves_a_record_holding_an_error_to_be_shown_as_it_is() {
        let line = r#"{"status":"A","display_path":<Error: Invalid UTF-8>,"path":""}"#;

        assert_eq!(
            parse_file(line),
            File {
                line: line.to_owned(),
                path: None,
                diff_type: None,
            }
        );
    }

    #[test]
    fn get_files() -> Result<()> {
        let test_repo = TestRepo::new()?;
        let file_path = test_repo.directory.path().join("README");

        // Initial state
        {
            let revision = test_repo.commander.get_current_revision()?;
            let files = test_repo.commander.get_files(&revision)?;
            assert_eq!(files, vec![]);
        }

        // Add file
        {
            fs::write(&file_path, b"AAA")?;

            let revision = test_repo.commander.get_current_revision()?;
            let files = test_repo.commander.get_files(&revision)?;
            assert_eq!(
                files,
                vec![File {
                    line: "A README".to_owned(),
                    path: Some("README".to_owned(),),
                    diff_type: Some(DiffType::Added,),
                },]
            );
        }

        // Commit
        test_repo.commander.jj(["new"]).run_void()?;

        // Modify file
        {
            fs::write(&file_path, b"BBB")?;

            let revision = test_repo.commander.get_current_revision()?;
            let files = test_repo.commander.get_files(&revision)?;
            assert_eq!(
                files,
                vec![File {
                    line: "M README".to_owned(),
                    path: Some("README".to_owned()),
                    diff_type: Some(DiffType::Modified)
                },]
            );
        }

        // Commit
        test_repo.commander.jj(["new"]).run_void()?;

        // Rename file into a directory
        let directory = test_repo.directory.path().join("dir");
        {
            fs::create_dir(&directory)?;
            fs::rename(&file_path, directory.join("README2"))?;

            // jj renders paths for display, so the separator is the platform's.
            let renamed = Path::new("dir").join("README2").display().to_string();

            let revision = test_repo.commander.get_current_revision()?;
            let files = test_repo.commander.get_files(&revision)?;
            assert_eq!(
                files,
                vec![File {
                    line: format!("R {{README => {renamed}}}"),
                    path: Some(renamed),
                    diff_type: Some(DiffType::Renamed)
                },]
            );
        }

        // Delete file, which is the rename with nothing left of it
        {
            fs::remove_dir_all(&directory)?;

            let revision = test_repo.commander.get_current_revision()?;
            let files = test_repo.commander.get_files(&revision)?;
            assert_eq!(
                files,
                vec![File {
                    line: "D README".to_owned(),
                    path: Some("README".to_owned()),
                    diff_type: Some(DiffType::Deleted)
                },]
            );
        }

        Ok(())
    }

    #[test]
    fn build_file_diff() -> Result<()> {
        let test_repo = TestRepo::new()?;

        let mut file_path = test_repo.directory.path().join("README");

        // Add file
        {
            fs::write(&file_path, b"AAA")?;
            let file = File {
                path: Some("README".to_string()),
                diff_type: Some(DiffType::Added),
                line: "A README".to_string(),
            };

            let revision = test_repo.commander.get_current_revision()?;
            assert_debug_snapshot!(run_file_diff(
                &test_repo.commander,
                &revision,
                &file,
                &DiffFormat::ColorWords,
                false
            )?);
            assert_debug_snapshot!(run_file_diff(
                &test_repo.commander,
                &revision,
                &file,
                &DiffFormat::Git,
                false
            )?);
        }

        // Commit
        test_repo.commander.jj(["new"]).run_void()?;

        // Modify file
        {
            fs::write(&file_path, b"BBB")?;
            let file = File {
                path: Some("README".to_string()),
                diff_type: Some(DiffType::Modified),
                line: "M README".to_string(),
            };

            let revision = test_repo.commander.get_current_revision()?;
            assert_debug_snapshot!(run_file_diff(
                &test_repo.commander,
                &revision,
                &file,
                &DiffFormat::ColorWords,
                true
            )?);
            assert_debug_snapshot!(run_file_diff(
                &test_repo.commander,
                &revision,
                &file,
                &DiffFormat::Git,
                true
            )?);
        }

        // Commit
        test_repo.commander.jj(["new"]).run_void()?;

        // Rename file
        {
            let file_path_new = test_repo.directory.path().join("README2");
            fs::rename(file_path, &file_path_new)?;
            file_path = file_path_new;

            // The path is the one get_files() resolved, while the line keeps
            // both names for display.
            let file = File {
                path: Some("README2".to_string()),
                diff_type: Some(DiffType::Renamed),
                line: "R {README => README2}".to_string(),
            };

            let revision = test_repo.commander.get_current_revision()?;
            assert_debug_snapshot!(run_file_diff(
                &test_repo.commander,
                &revision,
                &file,
                &DiffFormat::ColorWords,
                true
            )?);
            assert_debug_snapshot!(run_file_diff(
                &test_repo.commander,
                &revision,
                &file,
                &DiffFormat::Git,
                true
            )?);
        }

        // Commit
        test_repo.commander.jj(["new"]).run_void()?;

        // Delete file
        {
            fs::remove_file(&file_path)?;
            let file = File {
                path: Some("README2".to_string()),
                diff_type: Some(DiffType::Deleted),
                line: "D README2".to_string(),
            };

            let revision = test_repo.commander.get_current_revision()?;
            assert_debug_snapshot!(run_file_diff(
                &test_repo.commander,
                &revision,
                &file,
                &DiffFormat::ColorWords,
                true
            )?);
            assert_debug_snapshot!(run_file_diff(
                &test_repo.commander,
                &revision,
                &file,
                &DiffFormat::Git,
                true
            )?);
        }

        Ok(())
    }

    #[test]
    fn the_pager_format_renders_the_git_diff_of_a_file() -> Result<()> {
        let test_repo = TestRepo::new()?;

        fs::write(test_repo.directory.path().join("README"), b"AAA")?;
        let file = File {
            path: Some("README".to_string()),
            diff_type: Some(DiffType::Added),
            line: "A README".to_string(),
        };

        let revision = test_repo.commander.get_current_revision()?;
        let output = run_file_diff(
            &test_repo.commander,
            &revision,
            &file,
            &DiffFormat::Pager(pager(r#"["sed", "s/^/rendered: /"]"#)),
            false,
        )?
        .expect("the file has a path to diff");

        assert!(
            output.contains("rendered: diff --git a/README b/README"),
            "the git diff did not go through the pager: {output}"
        );

        Ok(())
    }

    #[test]
    fn parse_conflict_reads_a_conflicted_file() {
        assert_eq!(
            parse_conflict(r#"{"path":"src/main.rs"}"#),
            Some(Conflict {
                path: "src/main.rs".to_owned()
            })
        );
    }

    /// A path may hold anything a JSON string can, runs of spaces included.
    #[test]
    fn parse_conflict_reads_a_path_with_spaces_in_it() {
        assert_eq!(
            parse_conflict(r#"{"path":"four    spaces.txt"}"#),
            Some(Conflict {
                path: "four    spaces.txt".to_owned()
            })
        );
    }

    /// Write the two files that conflict below, of two different name
    /// lengths, so that only one of them can be the widest.
    fn write_conflicting_files(test_repo: &TestRepo, content: &[u8]) -> Result<()> {
        fs::write(test_repo.directory.path().join("README"), content)?;
        fs::write(
            test_repo.directory.path().join("a much longer name.txt"),
            content,
        )?;
        Ok(())
    }

    /// The two changes that conflict with each other, as siblings.
    fn create_conflicting_changes(test_repo: &TestRepo) -> Result<(Revision, Revision)> {
        let root = test_repo.commander.get_current_revision()?;

        test_repo.commander.run_new(&root.commit_id)?;
        let revision1 = test_repo.commander.get_current_revision()?;
        write_conflicting_files(test_repo, b"AAA")?;

        test_repo.commander.run_new(&root.commit_id)?;
        let revision2 = test_repo.commander.get_current_revision()?;
        write_conflicting_files(test_repo, b"BBB")?;

        Ok((revision1, revision2))
    }

    fn conflicted_paths(conflicts: &[Conflict]) -> Vec<&str> {
        conflicts
            .iter()
            .map(|conflict| conflict.path.as_str())
            .collect()
    }

    #[test]
    fn get_conflicts() -> Result<()> {
        let test_repo = TestRepo::new()?;

        let (revision1, revision2) = create_conflicting_changes(&test_repo)?;

        test_repo
            .commander
            .jj([
                "rebase",
                "-s",
                revision2.change_id.as_str(),
                "-d",
                revision1.change_id.as_str(),
            ])
            .run_void()?;

        let revision = test_repo.commander.get_current_revision()?;

        let conflicts = test_repo.commander.get_conflicts(&revision.commit_id)?;

        assert_eq!(
            conflicted_paths(&conflicts),
            ["README", "a much longer name.txt"]
        );

        Ok(())
    }

    /// A merge is where the change itself has nothing to show: the conflict
    /// is already in the tree the parents merge to, so no file is listed as
    /// changed.
    #[test]
    fn get_conflicts_of_a_merge() -> Result<()> {
        let test_repo = TestRepo::new()?;

        let (revision1, revision2) = create_conflicting_changes(&test_repo)?;

        // By change ID, as writing the files moved both changes on from the
        // commits they were looked up as.
        let parents = Revset::union([&revision1.change_id, &revision2.change_id])
            .expect("two change IDs are not an empty union");
        test_repo.commander.run_new(parents)?;

        let revision = test_repo.commander.get_current_revision()?;

        assert_eq!(test_repo.commander.get_files(&revision)?, vec![]);

        let conflicts = test_repo.commander.get_conflicts(&revision.commit_id)?;

        assert_eq!(
            conflicted_paths(&conflicts),
            ["README", "a much longer name.txt"]
        );

        Ok(())
    }
}
