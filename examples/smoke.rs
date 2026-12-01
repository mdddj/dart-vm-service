//! Runs a broad sweep of the typed API against a live VM and reports what fails.
//!
//! ```text
//! flutter run -d macos            # or: dart --observe=8181 app.dart
//! cargo run --example smoke -- http://127.0.0.1:PORT/TOKEN=/
//! ```
//!
//! Every call is reported on its own line: `ok` with a short summary, or `FAIL` with
//! the error. The process exits non-zero when anything failed, so this doubles as an
//! end-to-end check before a release. Debugger calls run last and always resume the
//! isolate.

use std::time::Duration;

use dart_vm_service::*;
use futures_util::StreamExt;
use serde::Serialize;

#[tokio::main]
async fn main() -> Result<()> {
    let url = std::env::args()
        .nth(1)
        .expect("usage: smoke <vm-service-url>");
    let vm = VmService::connect(&url).await?;
    let mut fails = 0usize;

    macro_rules! check {
        ($label:literal, $call:expr) => {
            match $call.await {
                Ok(value) => println!("  ok   {:<32} {}", $label, summary(&value)),
                Err(err) => {
                    fails += 1;
                    println!("  FAIL {:<32} {}", $label, err);
                }
            }
        };
    }

    println!("\n== vm ==");
    check!("get_version", vm.get_version());
    check!("get_vm", vm.get_vm());
    check!("get_supported_protocols", vm.get_supported_protocols());
    check!("get_flag_list", vm.get_flag_list());
    check!("registered_services", vm.registered_services());
    check!("has_flutter_tools", vm.has_flutter_tools());

    let isolate = vm.main_isolate().await?;
    let id = isolate.id.clone();
    println!("\n== isolate {} ==", isolate.name);

    check!("get_isolate", vm.get_isolate(&id));
    check!("get_isolate_pause_event", vm.get_isolate_pause_event(&id));
    check!("get_memory_usage", vm.get_memory_usage(&id));
    check!("get_ports", vm.get_ports(&id));
    match vm.get_queued_microtasks(&id).await {
        Ok(m) => println!("  ok   {:<32} {}", "get_queued_microtasks", summary(&m)),
        Err(e) if e.rpc_code() == Some(RpcErrorCode::FeatureDisabled) => {
            println!(
                "  skip {:<32} needs the VM flag --profile-microtasks",
                "get_queued_microtasks"
            )
        }
        Err(e) => {
            fails += 1;
            println!("  FAIL {:<32} {}", "get_queued_microtasks", e);
        }
    }
    let group_id = vm.get_isolate(&id).await?.isolate_group_id;
    check!(
        "get_isolate_group_memory_usage",
        vm.get_isolate_group_memory_usage(&group_id)
    );
    check!("get_process_memory_usage", vm.get_process_memory_usage());
    check!("get_stack", vm.get_stack(&id, Some(8), None));

    println!("\n== objects ==");
    let scripts = vm.get_scripts(&id).await?;
    println!("       {} scripts", scripts.scripts.len());
    if let Some(script) = scripts.scripts.iter().find(|s| !s.uri.contains("dart:")) {
        check!("get_script", vm.get_script(&id, &script.id));
        check!(
            "get_source_report",
            vm.get_source_report(
                &id,
                &[
                    SourceReportKind::Coverage,
                    SourceReportKind::PossibleBreakpoints
                ],
                SourceReportOptions::default().script_id(script.id.clone()),
            )
        );
    }
    if let Some(library) = vm
        .get_isolate(&id)
        .await?
        .libraries
        .iter()
        .find(|l| l.uri.starts_with("package:"))
    {
        check!("get_library", vm.get_library(&id, &library.id));
        check!(
            "lookup_package_uris",
            vm.lookup_package_uris(&id, &[library.uri.as_str()])
        );
        check!(
            "lookup_resolved_package_uris",
            vm.lookup_resolved_package_uris(&id, &[library.uri.as_str()], Some(true))
        );
    }
    let classes = vm.get_class_list(&id).await?;
    println!("       {} classes", classes.classes.len());
    if let Some(class) = classes
        .classes
        .iter()
        .find(|c| !c.name.starts_with('_') && c.name != "Object")
    {
        check!("get_class", vm.get_class(&id, &class.id));
        check!(
            "get_instances",
            vm.get_instances(&id, &class.id, 3, InstancesOptions::default())
        );
        check!(
            "get_retaining_path",
            vm.get_retaining_path(&id, &class.id, 4, None)
        );
    }

    println!("\n== profiler ==");
    check!(
        "get_allocation_profile",
        vm.get_allocation_profile(&id, AllocationProfileOptions::default().gc(true),)
    );
    check!(
        "get_cpu_samples",
        vm.get_cpu_samples(&id, TimeRange::new(0, 1_000_000),)
    );
    check!(
        "get_perfetto_cpu_samples",
        vm.get_perfetto_cpu_samples(&id, None)
    );
    check!("get_vm_timeline_flags", vm.get_vm_timeline_flags());
    check!("get_vm_timeline_micros", vm.get_vm_timeline_micros());

    println!("\n== streams ==");
    match vm.subscribe(StreamId::Vm).await {
        Ok(mut events) => {
            let got = tokio::time::timeout(Duration::from_secs(2), events.next())
                .await
                .ok()
                .flatten();
            println!("  ok   {:<32} first event {:?}", "subscribe(vm)", got);
        }
        Err(err) => {
            fails += 1;
            println!("  FAIL {:<32} {}", "subscribe(vm)", err);
        }
    }
    check!("stream_cancel", vm.stream_cancel(StreamId::Vm));

    if vm.is_flutter(&id).await.unwrap_or(false) {
        println!("\n== flutter extensions ==");
        check!("is_flutter", vm.is_flutter(&id));
        check!("flutter_extensions", vm.flutter_extensions(&id));
        check!(
            "flutter_toggle(debugPaint)",
            vm.flutter_toggle(&id, FlutterToggle::DebugPaint)
        );
        check!("time_dilation", vm.time_dilation(&id));
        check!(
            "dump(debugDumpFocusTree)",
            dump_len(&vm, &id, FlutterDump::FocusTree)
        );

        println!("\n== dart:io extensions ==");
        check!("io_get_version", vm.io_get_version(&id));
        check!("http_logging_enabled", vm.http_logging_enabled(&id));
        check!("get_http_profile", vm.get_http_profile(&id, None));
        check!("socket_profiling_enabled", vm.socket_profiling_enabled(&id));
        check!("get_socket_profile", vm.get_socket_profile(&id));
    }

    println!("\n== debugger (pause / resume) ==");
    check!("pause", vm.pause(&id));
    match vm.get_stack(&id, Some(5), None).await {
        // `pause` interrupts the event loop, which has no Dart frame, so
        // evaluateInFrame can only be exercised from a breakpoint pause.
        Ok(stack) if stack.frames.is_empty() => {
            println!(
                "  skip {:<32} no Dart frame (PauseInterrupted)",
                "get_stack(paused)"
            )
        }
        Ok(stack) => {
            println!(
                "  ok   {:<32} {} frame(s)",
                "get_stack(paused)",
                stack.frames.len()
            );
            check!(
                "evaluate_in_frame",
                vm.evaluate_in_frame(&id, 0, "1 + 1", EvalOptions::default())
            );
        }
        Err(err) => {
            fails += 1;
            println!("  FAIL {:<32} {}", "get_stack(paused)", err);
        }
    }
    if let Some(library) = vm
        .get_isolate(&id)
        .await?
        .libraries
        .iter()
        .find(|l| l.uri.starts_with("package:"))
        .map(|l| l.id.clone())
    {
        check!(
            "evaluate(library)",
            vm.evaluate(&id, &library, "1 + 1", EvalOptions::default())
        );
    }
    check!("resume", vm.resume(&id));

    println!(
        "\n{}",
        if fails == 0 {
            "all checks passed".to_string()
        } else {
            format!("{fails} check(s) failed")
        }
    );
    if fails > 0 {
        std::process::exit(1);
    }
    Ok(())
}

async fn dump_len(vm: &VmService, id: &str, dump: FlutterDump) -> Result<usize> {
    Ok(vm.dump_flutter(id, dump).await?.lines().count())
}

fn summary<T: Serialize>(value: &T) -> String {
    let json = serde_json::to_value(value).unwrap_or_default();
    let text = match &json {
        serde_json::Value::Object(map) => map
            .iter()
            .map(|(k, v)| format!("{k}={}", short(v)))
            .collect::<Vec<_>>()
            .join(" "),
        other => short(other),
    };
    if text.len() > 110 {
        format!("{}…", truncate(&text, 110))
    } else {
        text
    }
}

fn short(value: &serde_json::Value) -> String {
    match value {
        serde_json::Value::Array(items) => format!("[{}]", items.len()),
        serde_json::Value::String(s) if s.len() > 40 => {
            format!("\"{}…\"", truncate(s, 40))
        }
        other => other.to_string(),
    }
}

/// Truncates on a UTF-8 boundary without `str::floor_char_boundary` (Rust 1.91+;
/// the crate supports 1.85).
fn truncate(text: &str, max: usize) -> &str {
    if text.len() <= max {
        return text;
    }
    let mut end = max;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}
