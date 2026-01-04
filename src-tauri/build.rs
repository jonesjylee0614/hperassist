fn main() {
    // 添加 sqlite3.lib 搜索路径
    println!("cargo:rustc-link-search=native={}\\sqlite3-lib", std::env::var("CARGO_MANIFEST_DIR").unwrap().replace("src-tauri", ""));
    
    tauri_build::build()
}

