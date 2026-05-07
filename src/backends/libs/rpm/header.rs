//! Header alias for RPM packages.

/// Header wrapper (currently aliases [`super::Package`]).
pub type Header = super::Package;

#[cfg(test)]
mod tests {
    use super::Header;
}
