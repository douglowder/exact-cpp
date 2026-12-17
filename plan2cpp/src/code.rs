//! Plan bytecode to C++. Each code body becomes one function over a value
//! stack and a locals stack, instruction by instruction, with `goto` for the
//! plan's forward jumps: a direct, checkable translation of the runner's VM.
//! Opcodes outside the subset are refused with their name.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

use exact_plan::bytecode::instructions;
use exact_plan::{Code, Opcode, Plan, Stdlib};

/// A decoded instruction (the runner's `Instruction`, copied out).
struct Ins {
    pc: usize,
    op: Opcode,
    args: [u64; 3],
    number: f64,
}

fn decode(plan: &Plan, body: Code) -> Result<Vec<Ins>, String> {
    instructions(plan.code(body))
        .map(|r| {
            r.map(|i| Ins {
                pc: i.pc,
                op: i.op,
                args: i.args,
                number: i.number,
            })
            .map_err(|e| format!("malformed code: {e:?}"))
        })
        .collect()
}

fn text(plan: &Plan, id: u64) -> Result<&str, String> {
    let id = u32::try_from(id).map_err(|e| format!("string id {id}: {e}"))?;
    Ok(plan.str(exact_plan::StrId(id)))
}

/// A C++ string literal for `s`, with every non-ASCII or special byte escaped in octal.
#[must_use]
pub fn cpp_string(s: &str) -> String {
    let mut out = String::from("\"");
    for b in s.bytes() {
        match b {
            b'"' => out.push_str("\\\""),
            b'\\' => out.push_str("\\\\"),
            0x20..=0x7e => out.push(char::from(b)),
            _ => {
                let _ = write!(out, "\\{b:03o}");
            }
        }
    }
    out.push('"');
    out
}

fn number(n: f64) -> Result<String, String> {
    if !n.is_finite() {
        return Err(format!("the number {n} has no C++ literal here"));
    }
    let text = format!("{n:?}");
    Ok(if text.contains(['.', 'e']) {
        text
    } else {
        format!("{text}.0")
    })
}

/// The router standard functions (LLP 1038 §3): `open` … `encodeRouteSegment`,
/// in roster order, then `fragment` (LLP 1153 D5). The runtime runs them on
/// the plan's positional Router.
pub const ROUTE_CALLS: [&str; 14] = [
    "open",
    "push",
    "replace",
    "back",
    "select",
    "go",
    "stack",
    "top",
    "depth",
    "params",
    "searchParam",
    "encodeURIComponent",
    "encodeRouteSegment",
    "fragment",
];

/// How the C++ target runs a stdlib call: a pure runtime function, a route
/// function the runtime answers through `Ctx::call` (its ordinal), or
/// `performanceNow`, the milliseconds since the app started (`Ctx::now`).
enum Call {
    Pure(&'static str),
    Route(u8),
    Now,
}

/// Arity of a stdlib call the backend admits, and how it runs.
fn stdlib(id: u64) -> Result<(usize, Call), String> {
    let ordinal = u8::try_from(id).map_err(|e| format!("stdlib id {id}: {e}"))?;
    let call = Stdlib::from_wire(ordinal);
    let f = match call {
        Some(Stdlib::ToFixed) => Call::Pure("rt::to_fixed"),
        Some(Stdlib::Max) => Call::Pure("rt::max"),
        Some(Stdlib::Min) => Call::Pure("rt::min"),
        Some(Stdlib::Floor) => Call::Pure("rt::floor"),
        Some(Stdlib::Ceil) => Call::Pure("rt::ceil"),
        Some(Stdlib::Round) => Call::Pure("rt::round"),
        Some(Stdlib::ToString) => Call::Pure("rt::to_string"),
        Some(Stdlib::Length) => Call::Pure("rt::length"),
        Some(Stdlib::IsEmpty) => Call::Pure("rt::is_empty"),
        Some(Stdlib::Trim) => Call::Pure("rt::trim"),
        Some(Stdlib::First) => Call::Pure("rt::first"),
        Some(Stdlib::Sum) => Call::Pure("rt::sum"),
        Some(Stdlib::Range) => Call::Pure("rt::range"),
        Some(Stdlib::Flat) => Call::Pure("rt::flat"),
        Some(Stdlib::Sin) => Call::Pure("rt::sin"),
        Some(Stdlib::Cos) => Call::Pure("rt::cos"),
        Some(Stdlib::ParseNumber) => Call::Pure("rt::parse_number"),
        Some(Stdlib::Includes) => Call::Pure("rt::includes"),
        Some(Stdlib::StartsWith) => Call::Pure("rt::starts_with"),
        Some(Stdlib::EndsWith) => Call::Pure("rt::ends_with"),
        Some(Stdlib::IndexOf) => Call::Pure("rt::index_of"),
        Some(Stdlib::At) => Call::Pure("rt::at"),
        Some(Stdlib::Join) => Call::Pure("rt::join"),
        Some(Stdlib::Split) => Call::Pure("rt::split"),
        Some(Stdlib::Concat) => Call::Pure("rt::concat"),
        Some(Stdlib::Slice) => Call::Pure("rt::slice"),
        Some(Stdlib::ReplaceAll) => Call::Pure("rt::replace_all"),
        Some(Stdlib::SortBy) => Call::Pure("rt::sort_by"),
        Some(Stdlib::PerformanceNow) => Call::Now,
        Some(c) if ROUTE_CALLS.contains(&c.name()) => Call::Route(ordinal),
        other => {
            return Err(format!(
                "the standard function {other:?} is not in the C++ target"
            ))
        }
    };
    let arity = call.map_or(0, Stdlib::arity);
    let admitted = if matches!(f, Call::Now) { 0..=0 } else { 1..=3 };
    if !admitted.contains(&arity) {
        return Err(format!(
            "the standard function {call:?} with {arity} arguments is not in the C++ target"
        ));
    }
    Ok((arity, f))
}

/// The field count of the record type `id`, which a `Record` instruction pops.
fn record_fields(plan: &Plan, id: u64) -> Result<usize, String> {
    let t = usize::try_from(id).map_err(|e| format!("type id {id}: {e}"))?;
    let ty = plan.types.get(t).ok_or_else(|| format!("no type {t}"))?;
    Ok(ty.fields.len as usize)
}

/// Stack effect of one instruction: (values popped, values pushed, locals delta).
fn effect(plan: &Plan, i: &Ins) -> Result<(usize, usize, isize), String> {
    use Opcode as O;
    Ok(match i.op {
        O::Record => (record_fields(plan, i.args[0])?, 1, 0),
        O::List => (usize::try_from(i.args[0]).map_err(|e| e.to_string())?, 1, 0),
        O::Number
        | O::Bool
        | O::Str
        | O::None
        | O::Unit
        | O::LoadSlot
        | O::LoadDerive
        | O::LoadResource
        | O::LoadParam
        | O::LoadItem
        | O::LoadIndex
        | O::LoadLocal => (0, 1, 0),
        O::Field | O::Not | O::Neg | O::Some | O::Unwrap => (1, 1, 0),
        O::Add
        | O::Sub
        | O::Mul
        | O::Div
        | O::Rem
        | O::Eq
        | O::Ne
        | O::Lt
        | O::Le
        | O::Gt
        | O::Ge
        | O::Concat => (2, 1, 0),
        O::JumpIfFalse | O::StoreSlot | O::Pop => (1, 0, 0),
        O::Jump | O::Return | O::JumpIfNone => (0, 0, 0),
        O::BindLocal => (1, 0, 1),
        O::DropLocal => (0, 0, -1),
        O::Call => (stdlib(i.args[0])?.0, 1, 0),
        // The list is popped here; the callback body runs with the item and
        // its index as the next two locals and leaves the value the loop
        // collects, which stands in for the result list at `args[0]`.
        O::Map | O::Filter => (1, 0, 2),
        O::Command => (usize::try_from(i.args[1]).map_err(|e| e.to_string())?, 0, 0),
        O::Send => (usize::try_from(i.args[2]).map_err(|e| e.to_string())?, 0, 0),
        O::NativeProps => (
            2 * usize::try_from(i.args[0]).map_err(|e| e.to_string())?,
            1,
            0,
        ),
        other => return Err(format!("the opcode {other:?} is not in the C++ target")),
    })
}

/// Maximum value-stack and locals depth, the locals depth before each
/// instruction, and a check that every path agrees at each label.
fn depths(plan: &Plan, code: &[Ins]) -> Result<(usize, usize, BTreeMap<usize, usize>), String> {
    let mut locals_before: BTreeMap<usize, usize> = BTreeMap::new();
    let mut at: BTreeMap<usize, (usize, usize)> = BTreeMap::new();
    let (mut stack, mut locals, mut max_stack, mut max_locals) = (0usize, 0usize, 0usize, 0usize);
    let mut live = true;
    let mut ends: Vec<usize> = Vec::new();
    for i in code {
        while ends.last() == Some(&i.pc) {
            ends.pop();
            locals -= 2;
        }
        if let Some(&(s, l)) = at.get(&i.pc) {
            if live && (s, l) != (stack, locals) {
                return Err(format!("stack depths disagree at {}", i.pc));
            }
            (stack, locals, live) = (s, l, true);
        }
        if !live {
            return Err(format!("unreachable code at {}", i.pc));
        }
        locals_before.insert(i.pc, locals);
        let (pop, push, delta) = effect(plan, i)?;
        stack = stack
            .checked_sub(pop)
            .ok_or_else(|| format!("stack underflow at {}", i.pc))?
            + push;
        locals = locals
            .checked_add_signed(delta)
            .ok_or_else(|| format!("locals underflow at {}", i.pc))?;
        (max_stack, max_locals) = (max_stack.max(stack), max_locals.max(locals));
        match i.op {
            Opcode::Jump | Opcode::JumpIfFalse | Opcode::JumpIfNone => {
                let target = usize::try_from(i.args[0]).map_err(|e| e.to_string())?;
                at.insert(target, (stack, locals));
                live = i.op != Opcode::Jump;
            }
            Opcode::Return => live = false,
            Opcode::Map | Opcode::Filter => {
                ends.push(usize::try_from(i.args[0]).map_err(|e| e.to_string())?);
            }
            _ => {}
        }
    }
    Ok((max_stack, max_locals, locals_before))
}

fn statement(plan: &Plan, i: &Ins) -> Result<String, String> {
    use Opcode as O;
    let a = i.args[0];
    Ok(match i.op {
        O::Number => format!("st[sp++] = V::num({});", number(i.number)?),
        O::Bool => format!("st[sp++] = V::boolean({});", a != 0),
        O::Str => format!("st[sp++] = V::str({});", cpp_string(text(plan, a)?)),
        O::None | O::Unit => "st[sp++] = V();".into(),
        O::LoadSlot => format!("st[sp++] = c.slot({a});"),
        O::LoadDerive => format!("st[sp++] = c.derive({a});"),
        O::LoadResource => format!("st[sp++] = c.resource({a});"),
        O::LoadParam => format!("st[sp++] = c.param({a});"),
        O::LoadLocal => format!("st[sp++] = lc[{a}];"),
        O::LoadItem => format!("st[sp++] = c.item({a});"),
        O::LoadIndex => format!("st[sp++] = c.index({a});"),
        O::Field => format!("st[sp - 1] = st[sp - 1].field({a});"),
        O::Record | O::List => {
            let (n, make) = if i.op == O::Record {
                (record_fields(plan, a)?, "record")
            } else {
                (usize::try_from(a).map_err(|e| e.to_string())?, "list")
            };
            format!("sp -= {n}; st[sp] = V::{make}(std::vector<V>(st + sp, st + sp + {n})); ++sp;")
        }
        O::Not => "st[sp - 1] = V::boolean(!st[sp - 1].b);".into(),
        O::Neg => "st[sp - 1] = V::num(-st[sp - 1].n);".into(),
        O::Some => "// some(v): the runtime holds it as v itself.".into(),
        O::Unwrap => "// unwrap(some(v)): the runtime holds it as v itself.".into(),
        O::Add
        | O::Sub
        | O::Mul
        | O::Div
        | O::Rem
        | O::Eq
        | O::Ne
        | O::Lt
        | O::Le
        | O::Gt
        | O::Ge
        | O::Concat => {
            let f = format!("{:?}", i.op).to_lowercase();
            format!("{{ V rhs = st[--sp]; st[sp - 1] = rt::{f}(st[sp - 1], rhs); }}")
        }
        O::Jump => format!("goto L{a};"),
        O::JumpIfFalse => format!("if (!st[--sp].b) goto L{a};"),
        // The option stays on the stack for whichever arm takes it.
        O::JumpIfNone => format!("if (st[sp - 1].k == V::K::None) goto L{a};"),
        O::StoreSlot => format!("c.write({a}, st[--sp]);"),
        O::Pop => "--sp;".into(),
        O::BindLocal => "lc[lp++] = st[--sp];".into(),
        O::DropLocal => "--lp;".into(),
        O::Call => call(a)?,
        O::Command => command(plan, i)?,
        O::Send => send(plan, i)?,
        O::NativeProps => format!(
            "sp -= {}; st[sp] = rt::native_props(&st[sp], {a}); ++sp;",
            2 * a
        ),
        O::Return => "return sp > 0 ? st[sp - 1] : V();".into(),
        other => return Err(format!("the opcode {other:?} is not in the C++ target")),
    })
}

fn call(id: u64) -> Result<String, String> {
    let (arity, f) = stdlib(id)?;
    Ok(match (f, arity) {
        (Call::Pure(f), 1) => format!("st[sp - 1] = {f}(st[sp - 1]);"),
        (Call::Pure(f), 2) => {
            format!("{{ V rhs = st[--sp]; st[sp - 1] = {f}(st[sp - 1], rhs); }}")
        }
        (Call::Pure(f), _) => format!(
            "{{ V arg3 = st[--sp]; V arg2 = st[--sp]; st[sp - 1] = {f}(st[sp - 1], arg2, arg3); }}"
        ),
        (Call::Route(n), 1) => format!("st[sp - 1] = c.call({n}, &st[sp - 1], 1);"),
        (Call::Route(n), _) => format!("--sp; st[sp - 1] = c.call({n}, &st[sp - 1], 2);"),
        (Call::Now, _) => "st[sp++] = c.now();".into(),
    })
}

/// A send to mutation `args[0]`: the data module's `args[1]` with `args[2]`
/// arguments, answered when the action's commit ends.
fn send(plan: &Plan, i: &Ins) -> Result<String, String> {
    let name = text(plan, i.args[1])?;
    let argc = i.args[2];
    Ok(format!(
        "sp -= {argc}; c.send({}, {}, st + sp, {argc});",
        i.args[0],
        cpp_string(name)
    ))
}

fn command(plan: &Plan, i: &Ins) -> Result<String, String> {
    let name = text(plan, i.args[0])?;
    let argc = i.args[1];
    Ok(format!(
        "sp -= {argc}; c.command({}, st + sp, {argc});",
        cpp_string(name)
    ))
}

/// The names of the commands `body` emits, without `preventDefault` (the
/// runtime handles it), added to `out` once each.
///
/// # Errors
/// A refusal naming a malformed instruction.
pub fn commands(plan: &Plan, body: Code, out: &mut Vec<String>) -> Result<(), String> {
    for i in decode(plan, body)? {
        if i.op != Opcode::Command {
            continue;
        }
        let name = text(plan, i.args[0])?;
        if name != "preventDefault" && !out.iter().any(|n| n == name) {
            out.push(name.to_string());
        }
    }
    Ok(())
}

/// Every send in `body`, in code order: its mutation, its source, and its
/// argument count.
///
/// # Errors
/// A refusal naming a malformed instruction.
pub fn sends(plan: &Plan, body: Code, out: &mut Vec<(u32, String, usize)>) -> Result<(), String> {
    for i in decode(plan, body)? {
        if i.op == Opcode::Send {
            let m = u32::try_from(i.args[0]).map_err(|e| e.to_string())?;
            let argc = usize::try_from(i.args[2]).map_err(|e| e.to_string())?;
            out.push((m, text(plan, i.args[1])?.to_string(), argc));
        }
    }
    Ok(())
}

/// A constant a code body can push.
#[derive(Debug, Clone, PartialEq)]
pub enum Const {
    Num(f64),
    Str(String),
}

/// The number and string constants `body` pushes, in code order.
///
/// # Errors
/// A refusal naming malformed code.
pub fn constants(plan: &Plan, body: Code) -> Result<Vec<Const>, String> {
    let mut out = Vec::new();
    for i in decode(plan, body)? {
        match i.op {
            Opcode::Number => out.push(Const::Num(i.number)),
            Opcode::Str => out.push(Const::Str(text(plan, i.args[0])?.to_string())),
            _ => {}
        }
    }
    Ok(out)
}

/// Whether `body` is one constant push and a return.
///
/// # Errors
/// A refusal naming malformed code.
pub fn is_constant(plan: &Plan, body: Code) -> Result<bool, String> {
    let code = decode(plan, body)?;
    Ok(code.len() == 2
        && matches!(
            code[0].op,
            Opcode::Number | Opcode::Str | Opcode::Bool | Opcode::None | Opcode::Unit
        ))
}

/// The literal a body that pushes one value and returns it gives.
#[derive(Debug, Clone, PartialEq)]
pub enum Literal {
    Num(f64),
    Str(String),
    EmptyList,
}

/// `body`'s literal when it is one push and a return; `None` otherwise.
///
/// # Errors
/// A refusal naming malformed code.
pub fn literal(plan: &Plan, body: Code) -> Result<Option<Literal>, String> {
    let code = decode(plan, body)?;
    if code.len() != 2 || code[1].op != Opcode::Return {
        return Ok(None);
    }
    Ok(match code[0].op {
        Opcode::Number => Some(Literal::Num(code[0].number)),
        Opcode::Str => Some(Literal::Str(text(plan, code[0].args[0])?.to_string())),
        Opcode::List if code[0].args[0] == 0 => Some(Literal::EmptyList),
        _ => None,
    })
}

/// A `map` or `filter` callback: where its body ends, the first of the two
/// locals the loop binds (the item and its index), and which of the two it is.
struct Callback {
    end: usize,
    base: usize,
    map: bool,
}

/// Each `Map` or `Filter` in `code`, by its own pc. Its two locals sit on top
/// of the locals in force where it stands, which `depths` reports.
fn callbacks(
    code: &[Ins],
    locals_before: &BTreeMap<usize, usize>,
) -> Result<BTreeMap<usize, Callback>, String> {
    let mut out = BTreeMap::new();
    for i in code {
        if !matches!(i.op, Opcode::Map | Opcode::Filter) {
            continue;
        }
        let end = usize::try_from(i.args[0]).map_err(|e| e.to_string())?;
        if end <= i.pc {
            return Err(format!("a callback at {} ends at {end}", i.pc));
        }
        let base = *locals_before
            .get(&i.pc)
            .ok_or_else(|| format!("no locals depth at {}", i.pc))?;
        out.insert(
            i.pc,
            Callback {
                end,
                base,
                map: i.op == Opcode::Map,
            },
        );
    }
    Ok(out)
}

/// Refuses a jump that leaves or enters a callback body. The generated loop is
/// a C++ block, so such a jump would skip the loop or enter it mid-flight.
fn jumps_stay_inside(code: &[Ins], bodies: &BTreeMap<usize, Callback>) -> Result<(), String> {
    for i in code {
        if !matches!(
            i.op,
            Opcode::Jump | Opcode::JumpIfFalse | Opcode::JumpIfNone
        ) {
            continue;
        }
        let target = usize::try_from(i.args[0]).map_err(|e| e.to_string())?;
        for (start, body) in bodies {
            let from = i.pc > *start && i.pc < body.end;
            let to = target > *start && target < body.end;
            if from != to {
                return Err(format!(
                    "a jump at {} crosses the callback body {start}..{}",
                    i.pc, body.end
                ));
            }
        }
    }
    Ok(())
}

/// One C++ function named `name` computing `body`.
///
/// # Errors
/// A refusal naming the first unsupported or malformed instruction.
pub fn function(plan: &Plan, body: Code, name: &str) -> Result<String, String> {
    let code = decode(plan, body)?;
    let (max_stack, max_locals, locals_before) = depths(plan, &code)?;
    let bodies = callbacks(&code, &locals_before)?;
    jumps_stay_inside(&code, &bodies)?;
    let targets: BTreeSet<u64> = code
        .iter()
        .filter(|i| {
            matches!(
                i.op,
                Opcode::Jump | Opcode::JumpIfFalse | Opcode::JumpIfNone
            )
        })
        .map(|i| i.args[0])
        .collect();
    let mut out = format!("static V {name}(Ctx& c) {{\n  (void)c;\n");
    let _ = writeln!(out, "  V st[{}]; int sp = 0;", max_stack.max(1));
    if max_locals > 0 {
        let _ = writeln!(out, "  V lc[{max_locals}]; int lp = 0;");
        if !bodies.is_empty() {
            out.push_str("  (void)lp;\n");
        }
    }
    let mut open: Vec<(usize, &Callback)> = Vec::new();
    for i in &code {
        while matches!(open.last(), Some((_, b)) if b.end == i.pc) {
            if let Some((start, b)) = open.pop() {
                out.push_str(&close(start, b));
            }
        }
        if targets.contains(&(i.pc as u64)) {
            let _ = writeln!(out, "L{}:", i.pc);
        }
        if let Some(b) = bodies.get(&i.pc) {
            out.push_str(&open_loop(i.pc, b));
            open.push((i.pc, b));
            continue;
        }
        let _ = writeln!(
            out,
            "  {}",
            statement(plan, i).map_err(|e| format!("{name}: {e}"))?
        );
    }
    while let Some((start, b)) = open.pop() {
        out.push_str(&close(start, b));
    }
    out.push_str("  return sp > 0 ? st[sp - 1] : V();\n}\n");
    Ok(out)
}

/// The head of a callback loop: the list comes off the stack and each run
/// binds the item and its index.
fn open_loop(start: usize, b: &Callback) -> String {
    let (base, end) = (b.base, b.end);
    format!(
        "  {{ const V src{start} = st[--sp]; std::vector<V> out{start};\n\
         \x20   for (size_t k{start} = 0; k{start} < src{start}.size(); ++k{start}) {{\n\
         \x20     lc[{base}] = (*src{start}.rec)[k{start}];\n\
         \x20     lc[{base} + 1] = V::num(static_cast<double>(k{start}));\n\
         \x20     // the callback body, {start}..{end}\n"
    )
}

/// The tail of a callback loop: `map` keeps what the body left, `filter`
/// keeps the item when the body left a true.
fn close(start: usize, b: &Callback) -> String {
    let base = b.base;
    let keep = if b.map {
        format!("out{start}.push_back(st[--sp]);")
    } else {
        format!("if (st[--sp].b) out{start}.push_back(lc[{base}]);")
    };
    format!("      {keep}\n    }}\n    st[sp++] = V::list(std::move(out{start}));\n  }}\n")
}

/// The `rt_vm` opcode for each admitted instruction (`poc/watcher-stream/vm/rt_vm.h`):
/// the same semantics as `statement`, as data.
fn vm_op(op: Opcode) -> Result<u8, String> {
    use Opcode as O;
    Ok(match op {
        O::Number => 1,
        O::Bool => 2,
        O::Str => 3,
        O::None | O::Unit => 4,
        O::LoadSlot => 5,
        O::LoadDerive => 6,
        O::LoadResource => 7,
        O::LoadParam => 8,
        O::LoadLocal => 9,
        O::LoadItem => 10,
        O::Field => 11,
        O::Record => 12,
        O::List => 13,
        O::Not => 14,
        O::Neg => 15,
        O::Some => 16,
        O::Add => 17,
        O::Sub => 18,
        O::Mul => 19,
        O::Div => 20,
        O::Rem => 21,
        O::Eq => 22,
        O::Ne => 23,
        O::Lt => 24,
        O::Le => 25,
        O::Gt => 26,
        O::Ge => 27,
        O::Concat => 28,
        O::Jump => 29,
        O::JumpIfFalse => 30,
        O::StoreSlot => 31,
        O::Pop => 32,
        O::BindLocal => 33,
        O::DropLocal => 34,
        O::Call => 35,
        O::Command => 36,
        O::Send => 37,
        O::NativeProps => 38,
        O::Return => 39,
        O::JumpIfNone => 40,
        O::Unwrap => 41,
        O::LoadIndex => 42,
        O::Map => 43,
        O::Filter => 44,
        other => return Err(format!("the opcode {other:?} is not in the C++ target")),
    })
}

/// The interpreter's code for a pure runtime function (`CallCode` in
/// `rt_vm.h`), which stands in for its address in a plan blob.
fn vm_call(f: &str) -> Option<u64> {
    Some(match f {
        "rt::to_fixed" => 1,
        "rt::max" => 2,
        "rt::min" => 3,
        "rt::floor" => 4,
        "rt::ceil" => 5,
        "rt::round" => 6,
        "rt::to_string" => 7,
        "rt::length" => 8,
        "rt::is_empty" => 9,
        "rt::trim" => 10,
        "rt::first" => 11,
        "rt::sum" => 12,
        "rt::range" => 13,
        "rt::flat" => 14,
        "rt::sin" => 15,
        "rt::cos" => 16,
        "rt::parse_number" => 17,
        "rt::includes" => 18,
        "rt::starts_with" => 19,
        "rt::ends_with" => 20,
        "rt::index_of" => 21,
        "rt::at" => 22,
        "rt::join" => 23,
        "rt::split" => 24,
        "rt::concat" => 25,
        "rt::slice" => 26,
        "rt::replace_all" => 27,
        "rt::sort_by" => 28,
        _ => return None,
    })
}

/// `body` as an `rt_vm::Ins` table named `kBC_<name>` and its `rt_vm::Body`
/// row (`{fn, code, count, max_stack, max_locals}`): the plan's own
/// instructions with jump targets as instruction indexes, record sizes and
/// stdlib calls resolved, and strings inline.
///
/// # Errors
/// A refusal naming the first unsupported or malformed instruction.
pub fn bytecode(plan: &Plan, body: Code, name: &str) -> Result<(String, String), String> {
    let code = decode(plan, body)?;
    let (max_stack, max_locals, _) = depths(plan, &code)?;
    // The interpreter's frame is fixed (`kMaxStack` and `kMaxLocals` in
    // rt_vm.h); the compiled C++ sizes its own and has no such bound.
    if max_stack > 32 || max_locals > 16 {
        return Err(format!(
            "{name}: the interpreter holds 32 stack and 16 locals; this body needs {max_stack} and {max_locals}"
        ));
    }
    let index: BTreeMap<u64, usize> = code
        .iter()
        .enumerate()
        .map(|(k, i)| (i.pc as u64, k))
        .collect();
    let mut rows = Vec::new();
    for ins in &code {
        let op = vm_op(ins.op).map_err(|e| format!("{name}: {e}"))?;
        let (mut first, mut second, third) = (ins.args[0], ins.args[1], ins.args[2]);
        let mut text_literal = "nullptr".to_string();
        let mut number_literal = "0.0".to_string();
        match ins.op {
            Opcode::Number => number_literal = number(ins.number)?,
            Opcode::Str => text_literal = cpp_string(text(plan, first)?),
            Opcode::Record => second = record_fields(plan, first)? as u64,
            Opcode::Jump | Opcode::JumpIfFalse | Opcode::JumpIfNone => {
                first = *index
                    .get(&first)
                    .ok_or_else(|| format!("{name}: no instruction at {first}"))?
                    as u64;
            }
            // Where the callback body ends, which is past the last
            // instruction when the body runs to the end of the code.
            Opcode::Map | Opcode::Filter => {
                first = index.get(&first).copied().unwrap_or(code.len()) as u64;
            }
            Opcode::Call => {
                let (arity, call) = stdlib(first)?;
                first = match call {
                    Call::Pure(f) => {
                        vm_call(f).ok_or_else(|| format!("{name}: no vm call for {f}"))?
                    }
                    Call::Now => 50,
                    Call::Route(route) => 100 + u64::from(route),
                };
                second = arity as u64;
            }
            Opcode::Command => {
                text_literal = cpp_string(text(plan, first)?);
                first = 0;
            }
            Opcode::Send => {
                text_literal = cpp_string(text(plan, second)?);
                second = 0;
            }
            _ => {}
        }
        rows.push(format!(
            "{{{op}, {first}u, {second}u, {third}u, {number_literal}, {text_literal}}}"
        ));
    }
    let table = format!(
        "static const rt_vm::Ins kBC_{name}[] = {{\n  {}\n}};\n",
        rows.join(",\n  ")
    );
    let row = format!(
        "{{{name}, kBC_{name}, {}, {}, {}}}",
        code.len(),
        max_stack.max(1),
        max_locals
    );
    Ok((table, row))
}
