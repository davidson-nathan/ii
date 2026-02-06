use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Capabilities {
    pub explicit_version: bool,
    pub search: bool,
    pub remove: bool,
    pub purge: bool,
    pub dry_run: bool,
    pub sudo_required: bool,
}
