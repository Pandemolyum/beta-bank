fn main() {
    // `sqlx::migrate!` puts the migrations into the program. Without this line,
    // Cargo does not notice a new file, and the program would not apply it.
    println!("cargo:rerun-if-changed=migrations");
}
