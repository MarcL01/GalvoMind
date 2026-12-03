fn main() {
    // Pre-render glyphs and images at build time so the MCU needs no font
    // rasteriser and the simulator renders byte-identical pixels.
    // TODO(phase-1): vendor an OFL font under ui/fonts/ so output does not
    // depend on the build machine's default system font.
    let config = slint_build::CompilerConfiguration::new()
        .embed_resources(slint_build::EmbedResourcesKind::EmbedForSoftwareRenderer);
    slint_build::compile_with_config("ui/device.slint", config).expect("compile device.slint");
}
