use embed_manifest::manifest::{DpiAwareness, ExecutionLevel};
use embed_manifest::{embed_manifest, new_manifest};

fn main() {
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some()
        && let Err(e) = embed_manifest(
            new_manifest("traypulse")
                .dpi_awareness(DpiAwareness::PerMonitorV2)
                .requested_execution_level(ExecutionLevel::AsInvoker),
        )
    {
        panic!("unable to embed manifest: {e}");
    }
    println!("cargo:rerun-if-changed=build.rs");
}
