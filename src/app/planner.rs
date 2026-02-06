use crate::core::errors::Result;
use crate::core::models::package::PackageType;

#[derive(Debug, Clone)]
pub struct InstallPlan {
    pub package: String,
    pub package_type: PackageType,
    pub steps: Vec<String>,
}

pub struct Planner;

impl Planner {
    pub fn plan_install(package: &str, pt: PackageType) -> Result<InstallPlan> {
         // In a real system, this would calculate dependencies and steps.
         // For now, it just wraps the intent.
         
         let steps = match pt {
             PackageType::Native => vec![format!("Install native package '{}'", package)],
             PackageType::Flatpak => vec![format!("Install flatpak '{}'", package)],
             _ => vec![format!("Install '{}' via {:?}", package, pt)],
         };
         
         Ok(InstallPlan {
             package: package.to_string(),
             package_type: pt,
             steps,
         })
    }
}
