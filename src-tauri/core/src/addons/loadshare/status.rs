//! What the interface shows of LoadShare, as one reading.

use super::GroupPhase;
use serde::Serialize;

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoadShareStatus {
    /// Your name in every group: the one you chose, else this computer's.
    pub name: String,
    pub save_folder: String,
    pub groups: Vec<GroupEntry>,
    /// The group this computer is in, or the one that just ended on its own.
    pub group: Option<GroupStatus>,
    /// Downloads in the current group, newest first.
    pub downloads: Vec<DownloadStatus>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupEntry {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupStatus {
    pub id: String,
    pub name: String,
    pub code: String,
    /// `connecting`, `connected` or `failed`.
    pub phase: GroupPhase,
    pub error: Option<String>,
    /// Downloads from this computer running now.
    pub uploads: u32,
    pub members: Vec<MemberStatus>,
    /// Names of members seen here before who aren't online now.
    pub offline: Vec<String>,
    pub items: Vec<ItemStatus>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemberStatus {
    pub id: u32,
    pub name: String,
    pub you: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemStatus {
    pub id: String,
    pub name: String,
    pub owner: String,
    pub total_bytes: u64,
    pub file_count: u64,
    pub folder: bool,
    pub mine: bool,
    /// Members downloading it from this computer, for your own items.
    pub uploads: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadStatus {
    pub item: String,
    pub name: String,
    pub owner: String,
    /// `starting`, `transferring`, `pausing`, `paused`, `done` or `failed`.
    pub phase: String,
    pub total_bytes: u64,
    pub done_bytes: u64,
    pub bytes_per_second: f64,
    pub file_count: u64,
    pub error: Option<String>,
}
