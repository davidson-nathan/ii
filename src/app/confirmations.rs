use crate::core::errors::Result;
use crate::cli::prompts;

pub struct Policy;

impl Policy {
    pub fn confirm_install(package: &str, system_wide: bool) -> Result<bool> {
        if system_wide {
            // Warn about system-wide changes if strictly user-mode is preferred
            // But here we rely on the prompt to generally confirm actions.
            // Using stderr to bypass piping if needed, but prompts::confirm uses stdout.
        }
        
        let msg = if system_wide {
             format!("Install '{}' system-wide?", package)
        } else {
             format!("Install '{}' to user space?", package)
        };
        
        prompts::confirm(&msg)
    }
    
     pub fn require_confirmation(msg: &str) -> Result<()> {
         if !prompts::confirm(msg)? {
             return Err(crate::core::errors::IiError::AbortedByUser);
         }
         Ok(())
     }
}
