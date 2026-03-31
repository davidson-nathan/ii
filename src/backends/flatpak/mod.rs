pub mod install;
pub mod query;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_module_exports() {
        // Verify the modules are public and can be accessed
        let _install = install::install;
        let _query = query::search;
    }
}
