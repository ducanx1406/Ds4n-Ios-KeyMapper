// Copyright (c) 2026 Ds4n — Licensed under the MIT License. See LICENSE and NOTICE.md.

fn main() {
    #[cfg(target_os = "windows")]
    {
        if std::path::Path::new("assets/ds4n-logo.ico").exists() {
            let mut res = winresource::WindowsResource::new();
            res.set_icon("assets/ds4n-logo.ico");
            res.set("ProductName", "Ds4n iOS Keymapper");
            res.set("FileDescription", "Ds4n iOS Keymapper — PC-to-iOS Screen View & Keymap Studio");
            res.set("LegalCopyright", "Copyright (c) 2026 Ds4n (MIT License)");
            res.compile().expect("Failed to compile Windows icon resource");
        }
    }
}
