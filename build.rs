use embed_manifest::manifest::{DpiAwareness, ExecutionLevel};
use embed_manifest::{embed_manifest, new_manifest};

fn main() {
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some()
        && let Err(e) = embed_manifest(
            new_manifest("taskmon")
                .dpi_awareness(DpiAwareness::PerMonitorV2)
                .requested_execution_level(ExecutionLevel::AsInvoker),
        )
    {
        println!("cargo:warning=unable to embed manifest: {e}");
    }
    println!("cargo:rerun-if-changed=build.rs");
}
