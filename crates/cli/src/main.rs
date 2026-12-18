fn version() -> &'static str {
    concat!(env!("CARGO_PKG_NAME"), " ", env!("CARGO_PKG_VERSION"))
}

fn main() {
    println!("{}", version());
}

#[cfg(test)]
mod tests {
    #[test]
    fn version_ends_with_the_package_version() {
        assert!(super::version().ends_with(env!("CARGO_PKG_VERSION")));
    }
}
