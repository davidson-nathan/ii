use crate::cli::WorkerTask;
use crate::core::errors::Result;
use crate::worker::Worker;

/// Handle internal worker commands
pub async fn execute(task: WorkerTask) -> Result<()> {
    match task {
        WorkerTask::Download {
            url,
            target,
            sha256,
        } => Worker::download(&url, &target, sha256).await,
        WorkerTask::Extract { source, target } => Worker::extract(&source, &target).await,
        WorkerTask::RegisterSelf {
            version,
            binary_path,
            repository_url,
        } => Worker::register_self(&version, &binary_path, &repository_url),
    }
}
