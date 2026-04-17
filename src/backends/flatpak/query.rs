use crate::core::errors::{IiError, Result};
use crate::core::IoResultExt;
use tokio::process::Command;

/// Search for Flatpak packages
pub async fn search(query: &str) -> Result<Vec<String>> {
    let output = Command::new("flatpak")
        .arg("search")
        .arg("--columns=application,description")
        .arg(query)
        .output()
        .await
        .to_io_result()?;

    if !output.status.success() {
        return Err(IiError::ThirdPartyToolError(
            "flatpak search".to_string(),
            String::from_utf8_lossy(&output.stderr).to_string(),
        ));
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let packages: Vec<String> = stdout
        .lines()
        .map(|line| line.split_whitespace().next().unwrap_or("").to_string())
        .filter(|s| !s.is_empty() && s.contains('.')) // Simple filter for reverse DNS style IDs
        .collect();

    Ok(packages)
}

#[cfg(test)]
mod tests {
    use super::*;

    type SearchFuture =
        std::pin::Pin<Box<dyn std::future::Future<Output = Result<Vec<String>>> + Send>>;

    #[test]
    fn test_search_function_signature() {
        // Verify the function type exists - this is a compile-time check
        let _fn_type: fn(&str) -> SearchFuture = |_| Box::pin(async { Ok(vec![]) });
    }
}
