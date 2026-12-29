fn main() {
    println!("cargo:rerun-if-changed=assets/differlogo.ico");
    winresource::WindowsResource::new()
        .set_icon("assets/differlogo.ico")
        .compile()
        .unwrap();
    let config = slint_build::CompilerConfiguration::new()
        .with_bundled_translations("lang")
        .with_default_translation_context(slint_build::DefaultTranslationContext::None);
    slint_build::compile_with_config("ui/app.slint", config).unwrap();
}