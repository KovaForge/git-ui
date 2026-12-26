//! Agent Experience (AX) CLI command handlers (`open`, `status`, `select`,
//! `focus`, `refresh`, `close`).

use crate::cli::{OpenConfig, SelectConfig, exit_code};
#[cfg(feature = "ui-gpui-runtime")]
use std::path::{Path, PathBuf};

#[cfg(feature = "ui-gpui-runtime")]
fn emit_response(response: &gitcomet_ui_gpui::CommandResponse, json: bool) -> i32 {
    if json {
        match serde_json::to_string_pretty(response) {
            Ok(text) => println!("{text}"),
            Err(err) => eprintln!("Failed to serialize response: {err}"),
        }
    } else if response.ok {
        if let Some(status) = response.status.as_ref() {
            println!("pid: {}", status.pid);
            if let Some(active) = status.active_repo.as_deref() {
                println!("active_repo: {active}");
            }
            if let Some(branch) = status.active_branch.as_deref() {
                println!("active_branch: {branch}");
            }
            if let Some(commit) = status.selected_commit.as_deref() {
                println!("selected_commit: {commit}");
            }
            if let Some(file) = status.selected_file.as_deref() {
                match status.diff_mode.as_deref() {
                    Some(mode) => println!("selected_file: {file} ({mode})"),
                    None => println!("selected_file: {file}"),
                }
            }
            println!("tabs ({}):", status.tabs.len());
            for tab in &status.tabs {
                let marker = if tab.active { "*" } else { " " };
                let branch = tab.branch.as_deref().unwrap_or("-");
                println!("  {marker} {} [{}]", tab.path, branch);
            }
        } else if let Some(msg) = response.message.as_deref() {
            println!("{msg}");
        }
    } else if let Some(err) = response.error.as_deref() {
        eprintln!("{err}");
    }
    if response.ok {
        exit_code::SUCCESS
    } else if response.running == Some(false) {
        exit_code::CANCELED
    } else {
        exit_code::ERROR
    }
}

#[cfg(feature = "ui-gpui-runtime")]
fn resolve_git_rev(repo: &Path, rev: &str) -> Result<String, String> {
    let output = std::process::Command::new("git")
        .arg("-C")
        .arg(repo)
        .arg("rev-parse")
        .arg("--verify")
        .arg(format!("{rev}^{{commit}}"))
        .output()
        .map_err(|err| format!("failed to run git rev-parse for '{rev}': {err}"))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            format!("could not resolve revision '{rev}' in {}", repo.display())
        } else {
            format!("could not resolve revision '{rev}': {stderr}")
        });
    }
    let sha = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if sha.is_empty() {
        return Err(format!("empty revision output for '{rev}'"));
    }
    Ok(sha)
}

#[cfg(feature = "ui-gpui-runtime")]
fn resolve_selection(
    repo: Option<&Path>,
    commit: Option<String>,
    branch: Option<String>,
    file: Option<PathBuf>,
    staged: bool,
    unstaged: bool,
) -> Result<gitcomet_ui_gpui::SelectionTarget, String> {
    let resolved_commit = if let Some(rev) = commit.as_deref() {
        match repo {
            Some(repo_path) => Some(resolve_git_rev(repo_path, rev)?),
            None => Some(rev.to_string()),
        }
    } else if let Some(branch_name) = branch.as_deref() {
        match repo {
            Some(repo_path) => resolve_git_rev(repo_path, branch_name).ok(),
            None => None,
        }
    } else {
        None
    };

    Ok(gitcomet_ui_gpui::SelectionTarget {
        commit: resolved_commit,
        file,
        branch,
        staged,
        unstaged,
    })
}

#[cfg(feature = "ui-gpui-runtime")]
fn spawn_detached_browser(path: &Path) -> Result<(), String> {
    let exe =
        std::env::current_exe().map_err(|err| format!("could not locate git-ui binary: {err}"))?;
    #[cfg(unix)]
    {
        let args = vec![exe.as_os_str().to_os_string(), path.as_os_str().to_os_string()];
        match crate::process_launch::launch(&args) {
            Ok(0) => Ok(()),
            Ok(code) => Err(format!("git-ui exited with status {code} while launching")),
            Err(err) => Err(format!("failed to launch git-ui: {err}")),
        }
    }
    #[cfg(not(unix))]
    {
        std::process::Command::new(exe)
            .arg(path)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .map(|_| ())
            .map_err(|err| format!("failed to launch git-ui: {err}"))
    }
}

#[cfg(feature = "ui-gpui-runtime")]
fn send_or_report(command: gitcomet_ui_gpui::BrowserCommand, json: bool) -> i32 {
    use gitcomet_ui_gpui::CommandResponse;
    match crate::browser_instance::send_control_command(command) {
        Ok(Some(response)) => emit_response(&response, json),
        Ok(None) => emit_response(
            &CommandResponse::not_running("no running Git UI instance found"),
            json,
        ),
        Err(err) => emit_response(&CommandResponse::err(err.to_string()), json),
    }
}

#[cfg(feature = "ui-gpui-runtime")]
pub(crate) fn run_open(config: OpenConfig) -> i32 {
    use gitcomet_ui_gpui::{BrowserCommand, BrowserOpenTarget, CommandResponse};
    let normalized = crate::browser_instance::normalize_browser_path(Some(config.path))
        .expect("path was provided");
    if !normalized.exists() {
        return emit_response(
            &CommandResponse::err(format!("path does not exist: {}", normalized.display())),
            config.json,
        );
    }

    let selection = match resolve_selection(
        Some(&normalized),
        config.commit,
        config.branch,
        config.file,
        false,
        false,
    ) {
        Ok(sel) => (!sel.is_empty()).then_some(sel),
        Err(err) => return emit_response(&CommandResponse::err(err), config.json),
    };

    let target = if config.new_window {
        BrowserOpenTarget::NewWindow
    } else {
        BrowserOpenTarget::ExistingWindow
    };

    let open_cmd = BrowserCommand::Open {
        path: Some(normalized.clone()),
        target,
        selection: selection.clone(),
    };

    match crate::browser_instance::send_control_command(open_cmd) {
        Ok(Some(resp)) => {
            if !resp.ok {
                return emit_response(&resp, config.json);
            }
            if let Some(sel) = selection {
                let final_resp = wait_and_select(&normalized, sel, std::time::Duration::from_secs(5))
                    .unwrap_or(resp);
                return emit_response(&final_resp, config.json);
            }
            emit_response(&resp, config.json)
        }
        Ok(None) => {
            if let Err(err) = spawn_detached_browser(&normalized) {
                return emit_response(&CommandResponse::err(err), config.json);
            }
            if !crate::browser_instance::wait_for_running(std::time::Duration::from_secs(15)) {
                return emit_response(
                    &CommandResponse::err("Git UI launched but did not become ready in time"),
                    config.json,
                );
            }
            if let Some(sel) = selection {
                if let Some(resp) =
                    wait_and_select(&normalized, sel, std::time::Duration::from_secs(8))
                {
                    return emit_response(&resp, config.json);
                }
            }
            let msg = format!("opened {}", normalized.display());
            emit_response(&CommandResponse::ok(msg), config.json)
        }
        Err(err) => emit_response(&CommandResponse::err(err.to_string()), config.json),
    }
}

#[cfg(feature = "ui-gpui-runtime")]
fn wait_and_select(
    repo: &Path,
    selection: gitcomet_ui_gpui::SelectionTarget,
    timeout: std::time::Duration,
) -> Option<gitcomet_ui_gpui::CommandResponse> {
    use gitcomet_ui_gpui::BrowserCommand;
    let deadline = std::time::Instant::now() + timeout;
    let mut last = None;
    while std::time::Instant::now() < deadline {
        if let Ok(Some(resp)) = crate::browser_instance::send_control_command(BrowserCommand::Select {
            repo: Some(repo.to_path_buf()),
            selection: selection.clone(),
        }) {
            if resp.ok {
                return Some(resp);
            }
            last = Some(resp);
        }
        std::thread::sleep(std::time::Duration::from_millis(120));
    }
    last
}

#[cfg(feature = "ui-gpui-runtime")]
pub(crate) fn run_status(json: bool) -> i32 {
    send_or_report(gitcomet_ui_gpui::BrowserCommand::Status, json)
}

#[cfg(feature = "ui-gpui-runtime")]
pub(crate) fn run_select(config: SelectConfig) -> i32 {
    use gitcomet_ui_gpui::{BrowserCommand, CommandResponse};
    let repo_path = config
        .repo
        .map(|p| crate::browser_instance::normalize_browser_path(Some(p)).expect("path provided"))
        .or_else(|| {
            crate::browser_instance::send_control_command(BrowserCommand::Status)
                .ok()
                .flatten()
                .and_then(|resp| resp.status)
                .and_then(|status| status.active_repo)
                .map(PathBuf::from)
        });
    let selection = match resolve_selection(
        repo_path.as_deref(),
        config.commit,
        config.branch,
        config.file,
        config.staged,
        config.unstaged,
    ) {
        Ok(sel) => sel,
        Err(err) => return emit_response(&CommandResponse::err(err), config.json),
    };
    send_or_report(
        BrowserCommand::Select {
            repo: repo_path,
            selection,
        },
        config.json,
    )
}

#[cfg(feature = "ui-gpui-runtime")]
pub(crate) fn run_focus(repo: Option<PathBuf>, json: bool) -> i32 {
    let normalized = repo.map(|p| crate::browser_instance::normalize_browser_path(Some(p)).unwrap());
    send_or_report(gitcomet_ui_gpui::BrowserCommand::Focus { repo: normalized }, json)
}

#[cfg(feature = "ui-gpui-runtime")]
pub(crate) fn run_refresh(repo: Option<PathBuf>, json: bool) -> i32 {
    let normalized = repo.map(|p| crate::browser_instance::normalize_browser_path(Some(p)).unwrap());
    send_or_report(
        gitcomet_ui_gpui::BrowserCommand::Refresh { repo: normalized },
        json,
    )
}

#[cfg(feature = "ui-gpui-runtime")]
pub(crate) fn run_close(path: PathBuf, json: bool) -> i32 {
    let normalized = crate::browser_instance::normalize_browser_path(Some(path)).unwrap();
    send_or_report(gitcomet_ui_gpui::BrowserCommand::Close { path: normalized }, json)
}

#[cfg(not(feature = "ui-gpui-runtime"))]
pub(crate) fn run_open(_config: OpenConfig) -> i32 {
    eprintln!("Git UI AX commands require the ui-gpui-runtime feature.");
    exit_code::ERROR
}
#[cfg(not(feature = "ui-gpui-runtime"))]
pub(crate) fn run_status(_json: bool) -> i32 {
    eprintln!("Git UI AX commands require the ui-gpui-runtime feature.");
    exit_code::ERROR
}
#[cfg(not(feature = "ui-gpui-runtime"))]
pub(crate) fn run_select(_config: SelectConfig) -> i32 {
    eprintln!("Git UI AX commands require the ui-gpui-runtime feature.");
    exit_code::ERROR
}
#[cfg(not(feature = "ui-gpui-runtime"))]
pub(crate) fn run_focus(_repo: Option<std::path::PathBuf>, _json: bool) -> i32 {
    eprintln!("Git UI AX commands require the ui-gpui-runtime feature.");
    exit_code::ERROR
}
#[cfg(not(feature = "ui-gpui-runtime"))]
pub(crate) fn run_refresh(_repo: Option<std::path::PathBuf>, _json: bool) -> i32 {
    eprintln!("Git UI AX commands require the ui-gpui-runtime feature.");
    exit_code::ERROR
}
#[cfg(not(feature = "ui-gpui-runtime"))]
pub(crate) fn run_close(_path: std::path::PathBuf, _json: bool) -> i32 {
    eprintln!("Git UI AX commands require the ui-gpui-runtime feature.");
    exit_code::ERROR
}
