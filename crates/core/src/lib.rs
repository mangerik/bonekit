//! Core library. Empty until the compiler work starts.

#[cfg(test)]
mod tests {
    #[test]
    fn builds_and_runs() {
        assert_eq!(env!("CARGO_PKG_VERSION").split('.').count(), 3);
    }
}
