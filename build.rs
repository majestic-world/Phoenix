use std::process::Command;

fn main() {
    for path in [
        "web/src",
        "web/public",
        "web/index.html",
        "web/package.json",
        "web/package-lock.json",
        "web/tsconfig.json",
        "web/vite.config.js",
        "web/build.mjs",
        "assets/phoenix.png",
        "assets/icons",
        "assets/file-icons",
        "assets/fonts",
    ] {
        println!("cargo:rerun-if-changed={path}");
    }
    assert!(
        Command::new("node")
            .arg("web/build.mjs")
            .status()
            .expect("Node.js 22+ is required to build Phoenix Web")
            .success(),
        "Phoenix Web build failed"
    );
    println!("cargo:rerun-if-changed=assets/phoenix.rc");
    println!("cargo:rerun-if-changed=assets/phoenix.ico");
    // Embeds the app icon; a no-op off Windows.
    embed_resource::compile("assets/phoenix.rc", embed_resource::NONE)
        .manifest_optional()
        .expect("compile assets/phoenix.rc");
}
