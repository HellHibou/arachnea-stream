use anyhow::{anyhow, bail, Context as _, Result};
use regex::Regex;
use rquickjs::{
    context::EvalOptions,
    function::{Rest, This},
    Coerced, Context, Ctx, Exception, FromJs, Function, Object, Persistent, Promise, Runtime,
    Value,
};
use rquickjs_jit::{Jit, JitConfig};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use tracing::trace;

/// One owned action sent to an isolated CPU worker; no VM handles cross threads.
struct Execution {
    /// Injected sources followed by pipeline sources, with diagnostic labels.
    sources: Vec<(String, String)>,
    /// Wall-clock execution budget, excluding queue residence.
    timeout: Duration,
    /// Last instant at which a worker may start this action.
    admission_deadline: Instant,
    /// Caller cancellation or response wait expiration.
    cancelled: Arc<AtomicBool>,
    /// Single response containing only owned Rust data.
    response: mpsc::SyncSender<Result<Vec<String>>>,
}

/// Process-local bounded worker pool; initialization failures remain contextualized.
static WORKERS: OnceLock<std::result::Result<mpsc::SyncSender<Execution>, String>> =
    OnceLock::new();

/// Evaluate global scripts in one isolated synchronous QuickJS JIT runtime.
///
/// # Arguments
///
/// * `texts` - Pipeline values interpreted as JavaScript sources, in order.
/// * `timeout_ms` - Positive wall-clock budget for the complete action on its worker.
/// * `response_body` - HTML supplying inline scripts when injection is enabled.
/// * `inject_html_scripts` - Whether to inject inline HTML scripts after configured scripts.
/// * `scripts` - Configured sources executed before HTML and pipeline sources.
///
/// # Returns
///
/// Enumerable numeric globals as `Name=Value`, followed by nonempty captured
/// `document.write` / `document.writeln` content as `document_write=...`.
///
/// # Errors
///
/// Rejects invalid durations, oversized sources, saturated or expired admission,
/// unavailable JIT, JavaScript exceptions/rejections, and execution/output limits.
/// The caller remains blocked while workers execute. Native asynchronous host APIs
/// are not installed; only returned JavaScript promises are awaited.
pub(super) fn apply(
    texts: Vec<String>,
    timeout_ms: u64,
    response_body: Option<&str>,
    inject_html_scripts: bool,
    scripts: &[String],
) -> Result<Vec<String>> {
    if timeout_ms == 0 {
        bail!("quickjs-jit: timeout_ms must be positive");
    }
    let timeout = Duration::from_millis(timeout_ms);
    let queue_timeout = Duration::from_millis(crate::JS_QUEUE_TIMEOUT_MS);
    let now = Instant::now();
    let wait = timeout
        .checked_add(queue_timeout)
        .filter(|duration| now.checked_add(*duration).is_some())
        .ok_or_else(|| anyhow!("quickjs-jit: timeout_ms is too large"))?;

    let source_bytes = scripts
        .iter()
        .chain(&texts)
        .map(String::len)
        .chain(response_body.filter(|_| inject_html_scripts).map(str::len))
        .try_fold(0usize, |total, length| total.checked_add(length))
        .filter(|total| *total <= crate::JS_MAX_SOURCE_BYTES)
        .ok_or_else(|| anyhow!("quickjs-jit: source byte limit exceeded"))?;
    trace!(source_bytes, "Prepare JavaScript action");

    let mut injected = scripts.to_vec();
    if let Some(html) = response_body.filter(|_| inject_html_scripts) {
        injected.extend(extract_html_scripts(html));
    }
    let sources = injected
        .into_iter()
        .take(crate::JS_MAX_SCRIPTS)
        .enumerate()
        .map(|(index, source)| (format!("injected source {index}"), source))
        .chain(
            texts
                .into_iter()
                .enumerate()
                .map(|(index, source)| (format!("pipeline source {index}"), source)),
        )
        .collect();
    let workers = WORKERS
        .get_or_init(build_workers)
        .as_ref()
        .map_err(|error| anyhow!("quickjs-jit worker initialization failed: {error}"))?;
    let (response, receiver) = mpsc::sync_channel(1);
    let cancelled = Arc::new(AtomicBool::new(false));
    let execution = Execution {
        sources,
        timeout,
        admission_deadline: Instant::now() + queue_timeout,
        cancelled: Arc::clone(&cancelled),
        response,
    };
    workers.try_send(execution).map_err(|error| match error {
        mpsc::TrySendError::Full(_) => anyhow!("quickjs-jit: execution queue is full"),
        mpsc::TrySendError::Disconnected(_) => anyhow!("quickjs-jit: workers are unavailable"),
    })?;
    let result = receiver.recv_timeout(wait);
    cancelled.store(true, Ordering::Relaxed);
    result.map_err(|error| anyhow!("quickjs-jit: response wait failed: {error}"))?
}

/// Start a fixed number of workers sharing a bounded admission queue.
fn build_workers() -> std::result::Result<mpsc::SyncSender<Execution>, String> {
    let (sender, receiver) = mpsc::sync_channel::<Execution>(crate::JS_QUEUE_CAPACITY);
    let receiver = Arc::new(Mutex::new(receiver));
    for index in 0..crate::JS_WORKERS {
        let receiver = Arc::clone(&receiver);
        std::thread::Builder::new()
            .name(format!("scrapyfy-js-{index}"))
            .spawn(move || loop {
                let request = match receiver.lock() {
                    Ok(receiver) => receiver.recv(),
                    Err(_) => return,
                };
                let Ok(execution) = request else { return };
                let result = if execution.cancelled.load(Ordering::Relaxed)
                    || Instant::now() >= execution.admission_deadline
                {
                    Err(anyhow!("quickjs-jit: execution admission expired"))
                } else {
                    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(&execution)))
                        .unwrap_or_else(|_| Err(anyhow!("quickjs-jit: worker execution panicked")))
                };
                let _ = execution.response.send(result);
            })
            .map_err(|error| error.to_string())?;
    }
    Ok(sender)
}

/// Execute an admitted action, destroying all context values before its JIT guard.
///
/// # Arguments
///
/// * `execution` - Owned inputs and cancellation state local to this worker.
fn run(execution: &Execution) -> Result<Vec<String>> {
    let started = Instant::now();
    let deadline = started
        .checked_add(execution.timeout)
        .ok_or_else(|| anyhow!("quickjs-jit: invalid execution deadline"))?;
    let runtime = Runtime::new().context("quickjs-jit: failed to create runtime")?;
    runtime.set_memory_limit(crate::JS_MEMORY_LIMIT_BYTES);
    runtime.set_max_stack_size(crate::JS_STACK_LIMIT_BYTES);
    let cancelled = Arc::clone(&execution.cancelled);
    runtime.set_interrupt_handler(Some(Box::new(move || {
        Instant::now() >= deadline || cancelled.load(Ordering::Relaxed)
    })));
    let config = JitConfig::builder()
        .max_code_bytes(crate::JS_JIT_CODE_BYTES)
        .max_metadata_bytes(crate::JS_JIT_METADATA_BYTES)
        .max_snapshot_bytes(crate::JS_JIT_SNAPSHOT_BYTES)
        .max_ir_bytes(crate::JS_JIT_IR_BYTES)
        .max_queue_len(crate::JS_JIT_QUEUE_CAPACITY)
        .compile_timeout_ms(crate::JS_JIT_COMPILE_TIMEOUT_MS)
        .workers(1)
        .build()
        .context("quickjs-jit: invalid compiler configuration")?;
    let jit = Jit::attach(&runtime, config).context("quickjs-jit: failed to attach compiler")?;
    jit.require_native()
        .context("quickjs-jit: unsupported native target")?;
    jit.poll();
    if !jit.metrics().native_enabled() {
        bail!("quickjs-jit: native compiler is unavailable");
    }
    let context = Context::full(&runtime).context("quickjs-jit: failed to create context")?;
    let output = Rc::new(RefCell::new(String::new()));
    let output_exceeded = Rc::new(Cell::new(false));
    let rejections = Rc::new(Cell::new(0usize));
    let tracker = Rc::clone(&rejections);
    runtime.set_host_promise_rejection_tracker(Some(Box::new(move |_, _, _, handled| {
        tracker.set(if handled {
            tracker.get().saturating_sub(1)
        } else {
            tracker.get().saturating_add(1)
        });
    })));
    context.with(|ctx| setup(&ctx, Rc::clone(&output), Rc::clone(&output_exceeded)))?;

    let result = (|| {
        for (label, source) in &execution.sources {
            check_deadline(deadline, &execution.cancelled)?;
            evaluate(
                &runtime,
                &context,
                &jit,
                source,
                label,
                deadline,
                &execution.cancelled,
            )?;
            if rejections.get() != 0 {
                bail!("quickjs-jit: unhandled promise rejection in {label}");
            }
            if output_exceeded.get() {
                bail!("quickjs-jit: document output byte limit exceeded in {label}");
            }
        }
        check_deadline(deadline, &execution.cancelled)?;
        let globals = context.with(|ctx| {
            ctx.eval::<String, _>(
                "Object.keys(globalThis).filter(key => typeof globalThis[key] === 'number')\
                 .map(key => `${key}=${globalThis[key]}`).join('\\n')",
            )
            .map_err(|error| js_error(error, "numeric output collection"))
        })?;
        let output = output.borrow();
        let written_bytes = if output.is_empty() {
            0
        } else {
            "document_write=".len() + output.len()
        };
        if globals.len().saturating_add(written_bytes) > crate::JS_MAX_OUTPUT_BYTES {
            bail!("quickjs-jit: combined output byte limit exceeded");
        }
        let mut result = globals
            .lines()
            .filter(|line| !line.is_empty())
            .map(str::to_owned)
            .collect::<Vec<_>>();
        if !output.is_empty() {
            result.push(format!("document_write={output}"));
        }
        check_deadline(deadline, &execution.cancelled)?;
        Ok(result)
    })();
    jit.poll();
    let metrics = jit.metrics();
    trace!(
        elapsed_ms = started.elapsed().as_millis(),
        installed = metrics.installed,
        native_entries = metrics.native_entries,
        osr_entries = metrics.osr_entries,
        compile_failures = metrics.compile_failures,
        compile_timeouts = metrics.compile_timeouts,
        "Complete JavaScript action"
    );
    result
}

/// Install replaceable browser stubs without adding numeric globals or host I/O.
///
/// # Arguments
///
/// * `ctx` - Fresh action context.
/// * `output` - Document write buffer owned by this action.
/// * `exceeded` - Sticky output limit failure, including when JavaScript catches it.
fn setup<'js>(ctx: &Ctx<'js>, output: Rc<RefCell<String>>, exceeded: Rc<Cell<bool>>) -> Result<()> {
    let document = Object::new(ctx.clone())?;
    for (name, newline) in [("write", false), ("writeln", true)] {
        let output = Rc::clone(&output);
        let exceeded = Rc::clone(&exceeded);
        let callback = Function::new(
            ctx.clone(),
            move |ctx: Ctx<'js>, args: Rest<Coerced<String>>| {
                let mut output = output.borrow_mut();
                let required = args
                    .0
                    .iter()
                    .try_fold(output.len() + usize::from(newline), |total, value| {
                        total.checked_add(value.0.len())
                    });
                if required.is_none_or(|length| {
                    length > crate::JS_MAX_OUTPUT_BYTES - "document_write=".len()
                }) {
                    exceeded.set(true);
                    return Err(Exception::throw_range(
                        &ctx,
                        "Document output byte limit exceeded",
                    ));
                }
                for value in args.0 {
                    output.push_str(&value.0);
                }
                if newline {
                    output.push('\n');
                }
                Ok(())
            },
        )?;
        document.set(name, callback)?;
    }
    ctx.globals().set("document", document)?;
    ctx.globals().set("window", Object::new(ctx.clone())?)?;
    Ok(())
}

/// Evaluate one non-strict global script and await its returned JavaScript promise.
///
/// # Arguments
///
/// * `runtime` - Action runtime used to advance jobs outside context locks.
/// * `context` - Shared global context for all sources of this action.
/// * `jit` - Attached compiler guard, polled outside context locks.
/// * `source` - Source text, never copied into logs or error messages.
/// * `label` - Diagnostic source category and index.
/// * `deadline` - Shared monotonic action deadline.
/// * `cancelled` - Caller cancellation state.
fn evaluate(
    runtime: &Runtime,
    context: &Context,
    jit: &Jit,
    source: &str,
    label: &str,
    deadline: Instant,
    cancelled: &AtomicBool,
) -> Result<()> {
    let evaluated = context.with(|ctx| {
        let mut options = EvalOptions::default();
        options.strict = false;
        let value: Value = ctx
            .eval_with_options(source, options)
            .map_err(|error| js_error(error, label))?;
        if let Some(promise) = value.as_promise() {
            let handler = Function::new(ctx.clone(), || ())?;
            promise
                .catch()?
                .call::<_, ()>((This(promise.clone()), handler))?;
            Ok(Some(Persistent::save(&ctx, promise.clone())))
        } else {
            // Preserve the historical final-value conversion without tracing its contents.
            Coerced::<String>::from_js(&ctx, value).map_err(|error| js_error(error, label))?;
            Ok::<_, anyhow::Error>(None)
        }
    });
    check_deadline(deadline, cancelled)?;
    let promise = evaluated?;
    let mut settled = promise.is_none();
    loop {
        check_deadline(deadline, cancelled)?;
        jit.poll();
        if !settled {
            settled = context.with(|ctx| {
                let promise = promise.as_ref().expect("pending promise is present");
                let restored: Promise = promise.clone().restore(&ctx)?;
                match restored.result::<Value>() {
                    Some(result) => {
                        let value = result.map_err(|error| js_error(error, label))?;
                        Coerced::<String>::from_js(&ctx, value)
                            .map_err(|error| js_error(error, label))?;
                        Ok::<_, anyhow::Error>(true)
                    }
                    None => Ok(false),
                }
            })?;
        }
        let ran_job = runtime
            .execute_pending_job()
            .map_err(|_| anyhow!("quickjs-jit: pending job failed in {label}"))?;
        if settled && !ran_job {
            return Ok(());
        }
        if !ran_job {
            std::thread::sleep(Duration::from_millis(crate::JS_PROMISE_POLL_MS));
        }
    }
}

/// Reject expired or abandoned actions between VM calls.
///
/// # Arguments
///
/// * `deadline` - Shared action deadline.
/// * `cancelled` - Whether the caller stopped waiting.
fn check_deadline(deadline: Instant, cancelled: &AtomicBool) -> Result<()> {
    if Instant::now() >= deadline || cancelled.load(Ordering::Relaxed) {
        bail!("quickjs-jit: execution deadline exceeded or action cancelled");
    }
    Ok(())
}

/// Contextualize engine failures without leaking substituted script data or thrown values.
///
/// # Arguments
///
/// * `error` - Engine error category, without reading the thrown JavaScript value.
/// * `label` - Source category/index or output phase.
fn js_error(error: rquickjs::Error, label: &str) -> anyhow::Error {
    anyhow!("quickjs-jit: JavaScript execution failed in {label}: {error}")
}

/// Extract inline script bodies without fetching external sources.
///
/// # Arguments
///
/// * `html` - HTML response containing optional inline scripts.
fn extract_html_scripts(html: &str) -> Vec<String> {
    static SCRIPT_RE: OnceLock<Regex> = OnceLock::new();
    SCRIPT_RE
        .get_or_init(|| Regex::new(r"(?is)<script[^>]*>(.*?)</script>").unwrap())
        .captures_iter(html)
        .map(|capture| capture[1].to_owned())
        .filter(|source| !source.trim().is_empty())
        .collect()
}

#[cfg(test)]
#[path = "../../../tests/scrapyfy/actions/exec_js.rs"]
mod tests;
