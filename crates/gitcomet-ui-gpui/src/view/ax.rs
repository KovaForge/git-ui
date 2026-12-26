//! Agent Experience (AX) helpers on `GitCometView` for querying and driving
//! open repository tabs from the authenticated CLI broker.

use super::*;
use crate::browser_requests::{RepoTabStatus, SelectionTarget};
use gitcomet_core::domain::{CommitId, DiffArea, DiffTarget};
use std::path::Path;

impl GitCometView {
    pub(crate) fn ax_repo_id_for_path(&self, path: &Path) -> Option<RepoId> {
        self.repo_id_for_path(path).or_else(|| {
            self.store
                .snapshot()
                .repos
                .iter()
                .find(|repo| repo.spec.workdir == path)
                .map(|repo| repo.id)
        })
    }

    pub(crate) fn ax_tab_statuses(&self, window_id: u64) -> Vec<RepoTabStatus> {
        let active_id = self.state.active_repo;
        self.state
            .repos
            .iter()
            .map(|repo| {
                let branch = repo.head_branch.ready().cloned();
                let selected_commit = repo
                    .history_state
                    .selected_commit
                    .as_ref()
                    .map(|id| id.as_ref().to_string());
                let (selected_file, diff_mode) = match repo.diff_state.diff_target.as_ref() {
                    Some(DiffTarget::WorkingTree { path, area, .. }) => {
                        let mode = match (repo.diff_state.content_preview, *area) {
                            (true, _) => "preview",
                            (false, DiffArea::Staged) => "staged",
                            (false, DiffArea::Unstaged) => "unstaged",
                        };
                        (Some(path.display().to_string()), Some(mode.to_string()))
                    }
                    Some(DiffTarget::Commit { path, .. }) => {
                        let mode = if repo.diff_state.content_preview {
                            "preview"
                        } else {
                            "commit"
                        };
                        (Some(path.display().to_string()), Some(mode.to_string()))
                    }
                    Some(DiffTarget::CommitRange { path, .. }) => (
                        path.as_ref().map(|p| p.display().to_string()),
                        Some("range".to_string()),
                    ),
                    None => (None, None),
                };
                RepoTabStatus {
                    path: repo.spec.workdir.display().to_string(),
                    window_id,
                    active: active_id == Some(repo.id),
                    branch,
                    selected_commit,
                    selected_file,
                    diff_mode,
                }
            })
            .collect()
    }

    pub(crate) fn ax_select(
        &mut self,
        repo_id: RepoId,
        selection: &SelectionTarget,
        cx: &mut gpui::Context<Self>,
    ) -> Result<String, String> {
        self.show_repository_canvas(cx);
        if self.state.active_repo != Some(repo_id) {
            self.store.dispatch(Msg::SetActiveRepo { repo_id });
        }

        let resolved_commit: Option<String> = if let Some(commit) = selection.commit.as_deref() {
            Some(commit.to_string())
        } else if let Some(branch) = selection.branch.as_deref() {
            self.state
                .repos
                .iter()
                .find(|repo| repo.id == repo_id)
                .and_then(|repo| repo.branches.ready())
                .and_then(|branches| {
                    branches
                        .iter()
                        .find(|b| b.name == branch)
                        .map(|b| b.target.as_ref().to_string())
                })
        } else {
            None
        };

        let mut actions = Vec::new();
        if let Some(sha) = resolved_commit.as_deref() {
            let commit_id = CommitId(sha.into());
            self.store.dispatch(Msg::SelectCommit {
                request_id: None,
                repo_id,
                commit_id: commit_id.clone(),
            });
            actions.push(format!("commit {sha}"));
            if let Some(file) = selection.file.as_ref() {
                self.store.dispatch(Msg::SelectDiff {
                    repo_id,
                    target: DiffTarget::commit(commit_id, file.clone()),
                });
                actions.push(format!("file {}", file.display()));
            }
        } else if let Some(file) = selection.file.as_ref() {
            let area = if selection.staged {
                DiffArea::Staged
            } else if selection.unstaged {
                DiffArea::Unstaged
            } else {
                self.state
                    .repos
                    .iter()
                    .find(|repo| repo.id == repo_id)
                    .and_then(|repo| {
                        let in_staged = repo
                            .staged_status
                            .ready()
                            .is_some_and(|list| list.iter().any(|entry| &entry.path == file));
                        if in_staged {
                            Some(DiffArea::Staged)
                        } else {
                            None
                        }
                    })
                    .unwrap_or(DiffArea::Unstaged)
            };
            self.store.dispatch(Msg::SelectDiff {
                repo_id,
                target: DiffTarget::working_tree(file.clone(), area),
            });
            let area_label = match area {
                DiffArea::Staged => "staged",
                DiffArea::Unstaged => "unstaged",
            };
            actions.push(format!("{area_label} file {}", file.display()));
        } else if let Some(branch) = selection.branch.as_deref() {
            return Err(format!(
                "branch '{branch}' could not be resolved to a commit in the loaded repository"
            ));
        }

        cx.notify();
        if actions.is_empty() {
            Ok("focused repository".to_string())
        } else {
            Ok(format!("selected {}", actions.join(", ")))
        }
    }

    pub(crate) fn ax_refresh(&mut self, repo_id: RepoId, cx: &mut gpui::Context<Self>) {
        self.store.dispatch(Msg::ReloadRepo { repo_id });
        cx.notify();
    }

    pub(crate) fn ax_close(&mut self, repo_id: RepoId, cx: &mut gpui::Context<Self>) {
        self.request_close_repos(vec![repo_id], None, cx);
        cx.notify();
    }
}
