fn main() {
    println!(
        "{} (beta-core {})",
        env!("CARGO_PKG_NAME"),
        beta_core::version()
    );
}
