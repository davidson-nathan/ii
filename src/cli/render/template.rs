//! Adaptive Template System
//!
//! This module provides a template system that renders sections only when data is available.
//! This allows for flexible output that adapts to the information present.

use std::fmt;

/// A section in a template that may or may not have data
#[derive(Debug, Clone)]
pub enum TemplateSection {
    /// Package information section
    PackageInfo {
        name: String,
        version: String,
        description: Option<String>,
        repository: Option<String>,
        size: Option<String>,
    },
    /// Optional dependencies section
    OptionalDeps { deps: Vec<DepInfo> },
    /// Required dependencies section
    RequiredDeps { deps: Vec<DepInfo> },
    /// Conflicts section
    Conflicts { packages: Vec<String> },
    /// Recommendations section (APT-style)
    Recommendations { packages: Vec<String> },
    /// Suggestions section (APT-style)
    Suggestions { packages: Vec<String> },
    /// Provides section (what this package provides)
    Provides { packages: Vec<String> },
    /// Replaces section
    Replaces { packages: Vec<String> },
    /// Download progress section
    DownloadProgress {
        current: u64,
        total: u64,
        speed: Option<String>,
        eta: Option<String>,
    },
    /// Custom section with title and content
    Custom { title: String, content: String },
}

/// Dependency information
#[derive(Debug, Clone)]
pub struct DepInfo {
    pub name: String,
    pub version: Option<String>,
    pub description: Option<String>,
}

impl DepInfo {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            version: None,
            description: None,
        }
    }

    pub fn with_version(mut self, version: impl Into<String>) -> Self {
        self.version = Some(version.into());
        self
    }

    pub fn with_description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }
}

impl TemplateSection {
    /// Check if this section has data to render
    pub fn has_data(&self) -> bool {
        match self {
            TemplateSection::PackageInfo { name, .. } => !name.is_empty(),
            TemplateSection::OptionalDeps { deps } => !deps.is_empty(),
            TemplateSection::RequiredDeps { deps } => !deps.is_empty(),
            TemplateSection::Conflicts { packages } => !packages.is_empty(),
            TemplateSection::Recommendations { packages } => !packages.is_empty(),
            TemplateSection::Suggestions { packages } => !packages.is_empty(),
            TemplateSection::Provides { packages } => !packages.is_empty(),
            TemplateSection::Replaces { packages } => !packages.is_empty(),
            TemplateSection::DownloadProgress { total, .. } => *total > 0,
            TemplateSection::Custom { content, .. } => !content.is_empty(),
        }
    }
}

impl fmt::Display for TemplateSection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TemplateSection::PackageInfo {
                name,
                version,
                description,
                repository,
                size,
            } => {
                writeln!(f, ":: Package: {}", name)?;
                write!(f, "   Version: {}", version)?;
                if let Some(repo) = repository {
                    write!(f, "\n   Repository: {}", repo)?;
                }
                if let Some(desc) = description {
                    write!(f, "\n   Description: {}", desc)?;
                }
                if let Some(s) = size {
                    write!(f, "\n   Size: {}", s)?;
                }
                Ok(())
            }
            TemplateSection::OptionalDeps { deps } => {
                writeln!(f, ":: Optional Dependencies:")?;
                for dep in deps {
                    write!(f, "   {}", dep.name)?;
                    if let Some(v) = &dep.version {
                        write!(f, " {}", v)?;
                    }
                    if let Some(d) = &dep.description {
                        write!(f, " - {}", d)?;
                    }
                    writeln!(f)?;
                }
                Ok(())
            }
            TemplateSection::RequiredDeps { deps } => {
                writeln!(f, ":: Dependencies:")?;
                for dep in deps {
                    write!(f, "   {}", dep.name)?;
                    if let Some(v) = &dep.version {
                        write!(f, " {}", v)?;
                    }
                    writeln!(f)?;
                }
                Ok(())
            }
            TemplateSection::Conflicts { packages } => {
                write!(f, ":: Conflicts: {}", packages.join(", "))?;
                Ok(())
            }
            TemplateSection::Recommendations { packages } => {
                write!(f, ":: Recommended: {}", packages.join(", "))?;
                Ok(())
            }
            TemplateSection::Suggestions { packages } => {
                write!(f, ":: Suggested: {}", packages.join(", "))?;
                Ok(())
            }
            TemplateSection::Provides { packages } => {
                write!(f, ":: Provides: {}", packages.join(", "))?;
                Ok(())
            }
            TemplateSection::Replaces { packages } => {
                write!(f, ":: Replaces: {}", packages.join(", "))?;
                Ok(())
            }
            TemplateSection::DownloadProgress {
                current,
                total,
                speed,
                eta,
            } => {
                let percent = if *total > 0 {
                    ((*current as f64 / *total as f64) * 100.0) as u8
                } else {
                    0
                };
                write!(f, "   Progress: {}%", percent)?;
                if let Some(s) = speed {
                    write!(f, " Speed: {}", s)?;
                }
                if let Some(e) = eta {
                    write!(f, " ETA: {}", e)?;
                }
                Ok(())
            }
            TemplateSection::Custom { title, content } => {
                write!(f, ":: {}\n{}", title, content)?;
                Ok(())
            }
        }
    }
}

/// A template that can render multiple sections
#[derive(Debug, Clone, Default)]
pub struct Template {
    sections: Vec<TemplateSection>,
}

impl Template {
    /// Create a new empty template
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a section to the template
    pub fn add_section(mut self, section: TemplateSection) -> Self {
        self.sections.push(section);
        self
    }

    /// Add a package info section
    pub fn package_info(mut self, name: impl Into<String>, version: impl Into<String>) -> Self {
        self.sections.push(TemplateSection::PackageInfo {
            name: name.into(),
            version: version.into(),
            description: None,
            repository: None,
            size: None,
        });
        self
    }

    /// Add description to the last package info section
    pub fn with_description(mut self, description: impl Into<String>) -> Self {
        if let Some(TemplateSection::PackageInfo {
            description: desc, ..
        }) = self.sections.last_mut()
        {
            *desc = Some(description.into());
        }
        self
    }

    /// Add repository to the last package info section
    pub fn with_repository(mut self, repository: impl Into<String>) -> Self {
        if let Some(TemplateSection::PackageInfo {
            repository: repo, ..
        }) = self.sections.last_mut()
        {
            *repo = Some(repository.into());
        }
        self
    }

    /// Add size to the last package info section
    pub fn with_size(mut self, size: impl Into<String>) -> Self {
        if let Some(TemplateSection::PackageInfo { size: pkg_size, .. }) = self.sections.last_mut()
        {
            *pkg_size = Some(size.into());
        }
        self
    }

    /// Add optional dependencies section
    pub fn optional_deps(mut self, deps: Vec<DepInfo>) -> Self {
        self.sections.push(TemplateSection::OptionalDeps { deps });
        self
    }

    /// Add required dependencies section
    pub fn required_deps(mut self, deps: Vec<DepInfo>) -> Self {
        self.sections.push(TemplateSection::RequiredDeps { deps });
        self
    }

    /// Add conflicts section
    pub fn conflicts(mut self, packages: Vec<String>) -> Self {
        self.sections.push(TemplateSection::Conflicts { packages });
        self
    }

    /// Add recommendations section
    pub fn recommendations(mut self, packages: Vec<String>) -> Self {
        self.sections
            .push(TemplateSection::Recommendations { packages });
        self
    }

    /// Add suggestions section
    pub fn suggestions(mut self, packages: Vec<String>) -> Self {
        self.sections
            .push(TemplateSection::Suggestions { packages });
        self
    }

    /// Add provides section
    pub fn provides(mut self, packages: Vec<String>) -> Self {
        self.sections.push(TemplateSection::Provides { packages });
        self
    }

    /// Add replaces section
    pub fn replaces(mut self, packages: Vec<String>) -> Self {
        self.sections.push(TemplateSection::Replaces { packages });
        self
    }

    /// Add custom section
    pub fn custom(mut self, title: impl Into<String>, content: impl Into<String>) -> Self {
        self.sections.push(TemplateSection::Custom {
            title: title.into(),
            content: content.into(),
        });
        self
    }

    /// Render the template, only showing sections with data
    pub fn render(&self) -> String {
        let mut output = String::new();
        let mut first = true;

        for section in &self.sections {
            if section.has_data() {
                if !first {
                    output.push('\n');
                }
                first = false;
                output.push_str(&section.to_string());
            }
        }

        output
    }

    /// Render all sections, even those without data
    pub fn render_all(&self) -> String {
        let mut output = String::new();
        let mut first = true;

        for section in &self.sections {
            if !first {
                output.push('\n');
            }
            first = false;
            output.push_str(&section.to_string());
        }

        output
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_template_package_info() {
        let template = Template::new()
            .package_info("vim", "9.0.0")
            .with_description("Vi IMproved - enhanced vi editor")
            .with_repository("core");

        let output = template.render();
        assert!(output.contains("vim"));
        assert!(output.contains("9.0.0"));
        assert!(output.contains("Vi IMproved"));
        assert!(output.contains("core"));
    }

    #[test]
    fn test_template_optional_deps() {
        let deps = vec![
            DepInfo::new("python").with_description("Python support"),
            DepInfo::new("ruby").with_description("Ruby support"),
        ];

        let template = Template::new()
            .package_info("vim", "9.0.0")
            .optional_deps(deps);

        let output = template.render();
        assert!(output.contains("Optional Dependencies"));
        assert!(output.contains("python"));
        assert!(output.contains("ruby"));
    }

    #[test]
    fn test_template_empty_sections_filtered() {
        let template = Template::new()
            .package_info("vim", "9.0.0")
            .optional_deps(vec![]) // Empty - should be filtered
            .conflicts(vec![]); // Empty - should be filtered

        let output = template.render();
        assert!(output.contains("vim"));
        assert!(!output.contains("Optional Dependencies"));
        assert!(!output.contains("Conflicts"));
    }

    #[test]
    fn test_dep_info() {
        let dep = DepInfo::new("python")
            .with_version(">=3.8")
            .with_description("Python interpreter");

        assert_eq!(dep.name, "python");
        assert_eq!(dep.version, Some(">=3.8".to_string()));
        assert_eq!(dep.description, Some("Python interpreter".to_string()));
    }

    #[test]
    fn test_section_has_data() {
        let section = TemplateSection::PackageInfo {
            name: "vim".to_string(),
            version: "9.0.0".to_string(),
            description: None,
            repository: None,
            size: None,
        };
        assert!(section.has_data());

        let empty_deps = TemplateSection::OptionalDeps { deps: vec![] };
        assert!(!empty_deps.has_data());
    }

    #[test]
    fn test_custom_section() {
        let template = Template::new().custom(
            "Installation Notes",
            "This package requires manual configuration",
        );

        let output = template.render();
        assert!(output.contains("Installation Notes"));
        assert!(output.contains("manual configuration"));
    }
}
