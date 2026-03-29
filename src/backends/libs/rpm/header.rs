//! Header alias for RPM packages.

/// Header wrapper (currently aliases [`super::Package`]).
pub type Header = super::Package;

#[cfg(test)]
mod tests {
    use super::Header;

    #[test]
    fn test_header_alias_is_usable() {
        let _consume_header: fn(&Header) = |_| {};
    }
}
