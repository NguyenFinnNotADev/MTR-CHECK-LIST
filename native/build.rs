fn main() {
    println!("cargo:rerun-if-changed=../src-tauri/icons/icon.ico");
    // The Windows resource compiler cannot open an icon whose path contains an apostrophe
    // ("NguyenFinn's …"), so embed a copy from the temp folder.
    let icon = std::env::temp_dir().join("mtr-check-list-icon.ico");
    std::fs::copy("../src-tauri/icons/icon.ico", &icon).expect("copy icon.ico to the temp folder");
    winresource::WindowsResource::new().set_icon(icon.to_str().unwrap()).set("ProductName", "MTR Check list").set("FileDescription", "MTR Check list by NguyenFinn").compile().expect("resources");
}
