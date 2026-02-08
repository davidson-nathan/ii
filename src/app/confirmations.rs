use crate::core::errors::Result;
use std::io::{self, Write};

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

        prompt_confirm(&msg)
    }
    
     pub fn require_confirmation(msg: &str) -> Result<()> {
         if !prompt_confirm(msg)? {
             return Err(crate::core::errors::IiError::AbortedByUser);
         }
         Ok(())
     }
}

fn prompt_confirm(message: &str) -> Result<bool> {
    print!("{} [y/N]: ", message);
    io::stdout().flush().map_err(crate::core::errors::IiError::IoError)?;

    let mut input = String::new();
    io::stdin()
        .read_line(&mut input)
        .map_err(crate::core::errors::IiError::IoError)?;

    let normalized = input.trim().to_lowercase();
    Ok(matches!(normalized.as_str(), "y" | "yes"))
}
