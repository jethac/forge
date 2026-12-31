fn main() {
    // Registered by jethac-forge-slint's build script (`links`).
    let ui = std::path::PathBuf::from(
        std::env::var_os("DEP_JETHAC_FORGE_SLINT_UI")
            .expect("jethac-forge-slint exports its Slint library"),
    );
    let config = slint_build::CompilerConfiguration::new()
        .with_library_paths(std::collections::HashMap::from([(
            "forge".to_string(),
            ui,
        )]))
        .with_style("fluent".into());
    slint_build::compile_with_config("ui/app.slint", config).expect("compile the example UI");
}
