//! Boots an app on Exact's runner and prints its state, which is what the C++
//! target's standard functions must give.
//!
//! Usage: `stdlib-ref APP.contract > reference.json`
//!
//! The app's data source answers nothing: every value comes from its own
//! slots and derives.

use std::fmt::Write;
use std::path::Path;
use std::process::ExitCode;

use exact_kernel::Kernel;
use exact_plan::Value as PlanValue;
use exact_runner::{DataError, DataSource, Runner, Viewport};
use serde_json::Value;

fn main() -> ExitCode {
    match run() {
        Ok(out) => {
            println!("{out}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("stdlib-ref: {e}");
            ExitCode::FAILURE
        }
    }
}

/// A data source with no sources of its own.
struct NoData;

impl DataSource for NoData {
    fn query(&mut self, source: &str, _: &[PlanValue]) -> Result<PlanValue, DataError> {
        Err(DataError::UnknownSource(source.into()))
    }
}

fn run() -> Result<String, String> {
    let args: Vec<String> = std::env::args().collect();
    let [_, app] = args.as_slice() else {
        return Err("usage: stdlib-ref APP.contract".into());
    };
    let plan = contract::compile_path(Path::new(app)).map_err(|e| format!("{app}: {e}"))?;
    let viewport = Viewport::sized(468.0, 466.0);
    let mut runner = Runner::boot(plan, NoData, Kernel::with_monospace(), viewport, "/")
        .map_err(|e| format!("boot: {e:?}"))?;
    runner.advance(0.0).map_err(|e| format!("advance: {e:?}"))?;
    // The agent's own text, not a re-serialized copy: how the runner prints a
    // number is part of what the C++ target has to match.
    let state = exact_runner::agent::handle(&runner, r#"{"op":"state"}"#);
    let derives: Value = serde_json::from_str(&state)
        .ok()
        .and_then(|v: Value| v.get("derives").cloned())
        .ok_or("the state has no derives")?;
    let mut out = String::new();
    for name in derives
        .as_object()
        .ok_or("derives is not an object")?
        .keys()
    {
        let at = state
            .find(&format!("\"{name}\":"))
            .ok_or_else(|| format!("no {name} in the state"))?;
        let from = at + name.len() + 3;
        let _ = writeln!(out, "{name} = {}", balanced(&state[from..]));
    }
    Ok(out)
}

/// The JSON value that `text` starts with, as the agent wrote it.
fn balanced(text: &str) -> &str {
    let (mut depth, mut quoted, mut escaped) = (0i32, false, false);
    for (at, c) in text.char_indices() {
        if escaped {
            escaped = false;
        } else if quoted {
            match c {
                '\\' => escaped = true,
                '"' => quoted = false,
                _ => {}
            }
        } else {
            match c {
                '"' => quoted = true,
                '[' | '{' => depth += 1,
                ']' | '}' if depth > 0 => depth -= 1,
                ',' | ']' | '}' if depth == 0 => return &text[..at],
                _ => {}
            }
        }
    }
    text
}
