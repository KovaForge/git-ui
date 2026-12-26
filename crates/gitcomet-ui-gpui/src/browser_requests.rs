//! Transport-neutral handles for repository and AX control requests forwarded to the UI.

use crate::{BrowserOpenRequest, BrowserOpenTarget};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::mpsc::SyncSender;

/// Sends requests from a broker thread to the UI event loop.
#[derive(Clone)]
pub struct BrowserRequestSender(smol::channel::Sender<BrowserOpenRequest>);

/// The receiving end consumed by `UiLaunch::browser_requests`.
pub struct BrowserRequestReceiver(pub(crate) smol::channel::Receiver<BrowserOpenRequest>);

/// Optional selection applied when opening or updating a repository view.
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub struct SelectionTarget {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<PathBuf>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    #[serde(default)]
    pub staged: bool,
    #[serde(default)]
    pub unstaged: bool,
}

impl SelectionTarget {
    pub fn is_empty(&self) -> bool {
        self.commit.is_none()
            && self.file.is_none()
            && self.branch.is_none()
            && !self.staged
            && !self.unstaged
    }
}

/// Control commands sent over the authenticated local broker to drive the live UI.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum BrowserCommand {
    Open {
        path: Option<PathBuf>,
        target: BrowserOpenTarget,
        selection: Option<SelectionTarget>,
    },
    Status,
    Select {
        repo: Option<PathBuf>,
        selection: SelectionTarget,
    },
    Focus {
        repo: Option<PathBuf>,
    },
    Refresh {
        repo: Option<PathBuf>,
    },
    Close {
        path: PathBuf,
    },
}

/// State of a single open repository tab returned by `status`.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct RepoTabStatus {
    pub path: String,
    pub window_id: u64,
    pub active: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub selected_commit: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub selected_file: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub diff_mode: Option<String>,
}

/// Aggregate state of the running Git UI instance.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct InstanceStatus {
    pub pid: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub active_repo: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub active_branch: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub selected_commit: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub selected_file: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub diff_mode: Option<String>,
    pub tabs: Vec<RepoTabStatus>,
}

/// Structured reply returned to an AX control client.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct CommandResponse {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub running: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pid: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<InstanceStatus>,
}

impl CommandResponse {
    pub fn ok(message: impl Into<String>) -> Self {
        Self {
            ok: true,
            running: Some(true),
            pid: Some(std::process::id()),
            message: Some(message.into()),
            error: None,
            status: None,
        }
    }

    pub fn ok_status(status: InstanceStatus) -> Self {
        let pid = status.pid;
        Self {
            ok: true,
            running: Some(true),
            pid: Some(pid),
            message: None,
            error: None,
            status: Some(status),
        }
    }

    pub fn err(error: impl Into<String>) -> Self {
        Self {
            ok: false,
            running: Some(true),
            pid: Some(std::process::id()),
            message: None,
            error: Some(error.into()),
            status: None,
        }
    }

    pub fn not_running(error: impl Into<String>) -> Self {
        Self {
            ok: false,
            running: Some(false),
            pid: None,
            message: None,
            error: Some(error.into()),
            status: None,
        }
    }
}

/// A control command paired with an optional reply channel.
pub struct BrowserControlRequest {
    pub command: BrowserCommand,
    pub reply: Option<SyncSender<CommandResponse>>,
}

/// Sends AX control requests from a broker thread to the UI event loop.
#[derive(Clone)]
pub struct BrowserControlSender(smol::channel::Sender<BrowserControlRequest>);

/// The receiving end consumed by `UiLaunch::browser_control_requests`.
pub struct BrowserControlReceiver(pub(crate) smol::channel::Receiver<BrowserControlRequest>);

/// Creates a control request channel without exposing the host's executor.
pub fn browser_control_channel() -> (BrowserControlSender, BrowserControlReceiver) {
    let (sender, receiver) = smol::channel::unbounded();
    (
        BrowserControlSender(sender),
        BrowserControlReceiver(receiver),
    )
}

impl BrowserControlSender {
    /// Queues a control request without blocking the broker thread.
    pub fn try_send(&self, request: BrowserControlRequest) -> Result<(), BrowserRequestClosed> {
        self.0.try_send(request).map_err(|_| BrowserRequestClosed)
    }
}

impl BrowserControlReceiver {
    /// Waits for the next control request.
    pub async fn recv(&self) -> Result<BrowserControlRequest, BrowserRequestClosed> {
        self.0.recv().await.map_err(|_| BrowserRequestClosed)
    }

    /// Takes an already queued control request, or `None` when there is none.
    pub fn try_recv(&self) -> Option<BrowserControlRequest> {
        self.0.try_recv().ok()
    }
}

/// The UI has stopped accepting repository requests.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BrowserRequestClosed;

impl std::fmt::Display for BrowserRequestClosed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the browser request channel is closed")
    }
}

impl std::error::Error for BrowserRequestClosed {}

/// Creates a channel without exposing the host's executor or transport.
pub fn browser_request_channel() -> (BrowserRequestSender, BrowserRequestReceiver) {
    let (sender, receiver) = smol::channel::unbounded();
    (
        BrowserRequestSender(sender),
        BrowserRequestReceiver(receiver),
    )
}

impl BrowserRequestSender {
    /// Queues a request without blocking the broker thread.
    pub fn try_send(&self, request: BrowserOpenRequest) -> Result<(), BrowserRequestClosed> {
        self.0.try_send(request).map_err(|_| BrowserRequestClosed)
    }
}

impl BrowserRequestReceiver {
    /// Waits for the next broker request without exposing an executor type.
    pub async fn recv(&self) -> Result<BrowserOpenRequest, BrowserRequestClosed> {
        self.0.recv().await.map_err(|_| BrowserRequestClosed)
    }

    /// Takes an already queued request, or `None` when there is none.
    pub fn try_recv(&self) -> Option<BrowserOpenRequest> {
        self.0.try_recv().ok()
    }
}
