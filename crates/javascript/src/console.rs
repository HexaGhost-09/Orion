//! `console` API bindings forwarding JavaScript log calls to Orion's [`Logger`].

use boa_engine::object::ObjectInitializer;
use boa_engine::property::Attribute;
use boa_engine::{js_string, Context, JsArgs, JsResult, JsValue, NativeFunction};
use logging::{LogLevel, LogRecord};

use crate::dom_bindings::HostState;

fn format_args(args: &[JsValue], context: &mut Context) -> JsResult<String> {
    let mut parts = Vec::with_capacity(args.len());
    for arg in args {
        let s = arg.to_string(context)?.to_std_string_escaped();
        parts.push(s);
    }
    Ok(parts.join(" "))
}

fn emit_console(
    level: LogLevel,
    method: &'static str,
    args: &[JsValue],
    context: &mut Context,
) -> JsResult<JsValue> {
    let message = format_args(args, context)?;
    if let Some(host) = context.get_data::<HostState>() {
        let record =
            LogRecord::new(level, "orion::js::console", message).with_field("method", method);
        let _ = host.logger().log_record(&record);
    }
    Ok(JsValue::undefined())
}

/// Registers the global `console` object (`log`, `info`, `warn`, `error`) on `context`.
pub(crate) fn register_console(context: &mut Context) -> JsResult<()> {
    let log_fn = NativeFunction::from_fn_ptr(|_this, args, ctx| {
        emit_console(LogLevel::Info, "log", args, ctx)
    });
    let info_fn = NativeFunction::from_fn_ptr(|_this, args, ctx| {
        emit_console(LogLevel::Info, "info", args, ctx)
    });
    let warn_fn = NativeFunction::from_fn_ptr(|_this, args, ctx| {
        emit_console(LogLevel::Warn, "warn", args, ctx)
    });
    let error_fn = NativeFunction::from_fn_ptr(|_this, args, ctx| {
        emit_console(LogLevel::Error, "error", args, ctx)
    });

    let console = ObjectInitializer::new(context)
        .function(log_fn, js_string!("log"), 0)
        .function(info_fn, js_string!("info"), 0)
        .function(warn_fn, js_string!("warn"), 0)
        .function(error_fn, js_string!("error"), 0)
        .build();

    context.global_object().set(
        js_string!("console"),
        console,
        false,
        context,
    )?;
    // Ensure global `console` is writable/configurable like standard browser hosts.
    let _ = Attribute::WRITABLE;
    Ok(())
}
