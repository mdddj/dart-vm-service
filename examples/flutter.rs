//! Drives the Flutter framework service extensions (`ext.flutter.*`).
//!
//! ```text
//! flutter run -d macos             # prints a VM service URL, or use `flutter attach`
//! cargo run --example flutter -- http://127.0.0.1:PORT/TOKEN=/
//! cargo run --example flutter -- http://127.0.0.1:PORT/TOKEN=/ widget-tree
//! ```

use dart_vm_service::*;

#[tokio::main]
async fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let url = args.next().expect("usage: flutter <vm-service-url> [dump]");
    let dump = args.next();

    let vm = VmService::connect(&url).await?;
    let isolate = vm.main_isolate().await?;

    if !vm.is_flutter(&isolate.id).await? {
        println!(
            "isolate `{}` registered no ext.flutter.* extension: not a Flutter app \
             (or still starting, the framework registers them on first frame)",
            isolate.name
        );
        return Ok(());
    }

    let extensions = vm.flutter_extensions(&isolate.id).await?;
    println!("{} Flutter extensions on this isolate", extensions.len());

    match dump.as_deref() {
        // Print one tree and stop: what a debugger's "dump widget tree" does.
        Some("widget-tree") => {
            println!("{}", vm.dump_flutter(&isolate.id, FlutterDump::App).await?)
        }
        Some("render-tree") => {
            println!(
                "{}",
                vm.dump_flutter(&isolate.id, FlutterDump::RenderTree)
                    .await?
            )
        }
        Some(other) => println!("unknown dump `{other}`; try widget-tree or render-tree"),
        None => {
            // Toggle debugPaint on, read it back, and restore it: the pattern every
            // IDE uses for its debug switches.
            for toggle in [
                FlutterToggle::DebugPaint,
                FlutterToggle::ShowPerformanceOverlay,
            ] {
                let before = vm.flutter_toggle(&isolate.id, toggle).await?;
                let after = vm.set_flutter_toggle(&isolate.id, toggle, !before).await?;
                println!("{toggle}: {before} -> {after}");
                vm.set_flutter_toggle(&isolate.id, toggle, before).await?;
            }

            println!("timeDilation: {}", vm.time_dilation(&isolate.id).await?);
        }
    }

    Ok(())
}
