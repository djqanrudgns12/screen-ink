fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows")
        && std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc")
    {
        // N/KN에서도 트레이까지 시작한다. 녹화기가 두 DLL을 확인한 뒤 처음으로 MF를 호출한다.
        println!("cargo:rustc-link-arg-bin=screen-ink=/DELAYLOAD:mfplat.dll");
        println!("cargo:rustc-link-arg-bin=screen-ink=/DELAYLOAD:mfreadwrite.dll");
        println!("cargo:rustc-link-arg-bin=screen-ink=delayimp.lib");
    }
    tauri_build::build()
}
