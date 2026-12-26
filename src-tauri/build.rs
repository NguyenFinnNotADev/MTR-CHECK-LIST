fn main() {
    // The Windows resource compiler cannot open an icon whose path contains an apostrophe
    // ("NguyenFinn's …"), so embed a copy from the temp folder.
    let icon = std::env::temp_dir().join("mtr-check-list-icon.ico");
    std::fs::copy("icons/icon.ico", &icon).expect("copy icons/icon.ico to the temp folder");
    let windows = tauri_build::WindowsAttributes::new().window_icon_path(icon);
    tauri_build::try_build(tauri_build::Attributes::new().windows_attributes(windows)).expect("tauri build script");
}
