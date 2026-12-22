fn main() {
    println!("cargo:rerun-if-changed=src/steam/exec_in_explorer.cpp");
    #[cfg(windows)]
    cc::Build::new()
        .cpp(true)
        .file("src/steam/exec_in_explorer.cpp")
        .compile("exec_in_explorer");
}
