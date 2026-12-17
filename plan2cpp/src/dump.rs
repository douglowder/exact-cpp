//! A readable listing of a plan: every table the C++ backend reads, with each
//! code body decoded instruction by instruction.

use std::fmt::Write;

use exact_plan::{Code, Plan};

fn code(plan: &Plan, body: Code, out: &mut String) {
    for ins in exact_plan::bytecode::instructions(plan.code(body)) {
        match ins {
            Ok(i) => {
                let _ = writeln!(
                    out,
                    "      {:>4} {:?} {:?} {}",
                    i.pc, i.op, i.args, i.number
                );
            }
            Err(e) => {
                let _ = writeln!(out, "      trap {e:?}");
            }
        }
    }
}

/// The component tables: each def, each use with its arguments, and each child slot.
fn components(plan: &Plan, out: &mut String) {
    for (i, d) in plan.component_defs.iter().enumerate() {
        let _ = writeln!(
            out,
            "component_def {i} {} arm {:?} props {:?}",
            plan.str(d.name),
            d.arm,
            d.props
        );
    }
    for (i, u) in plan.component_uses.iter().enumerate() {
        let _ = writeln!(
            out,
            "component_use {i} def {:?} parent {:?} arm {:?} order {} args {:?}",
            u.def, u.parent, u.arm, u.order, u.args
        );
        for a in u.args.iter() {
            let _ = writeln!(out, "    arg");
            code(plan, plan.arg(a).expr, out);
        }
    }
    for (i, s) in plan.component_slots.iter().enumerate() {
        let _ = writeln!(
            out,
            "component_slot {i} def {:?} parent {:?} arm {:?} order {}",
            s.def, s.parent, s.arm, s.order
        );
    }
}

/// The listing.
#[must_use]
pub fn dump(plan: &Plan) -> String {
    let mut out = String::new();
    for (i, t) in plan.types.iter().enumerate() {
        let _ = writeln!(
            out,
            "type {i}: {:?} {:?} fields {:?} name {:?}",
            t.kind,
            t.elem,
            t.fields,
            plan.str(t.name)
        );
    }
    for (i, s) in plan.slots.iter().enumerate() {
        let _ = writeln!(
            out,
            "slot {i} {} ty {:?} owner {:?} late {}",
            plan.str(s.name),
            s.ty,
            s.owner,
            s.late
        );
        code(plan, s.init, &mut out);
    }
    for (i, d) in plan.derives.iter().enumerate() {
        let _ = writeln!(
            out,
            "derive {i} {} ty {:?} owner {:?}",
            plan.str(d.name),
            d.ty,
            d.owner
        );
        code(plan, d.body, &mut out);
    }
    for (i, r) in plan.resources.iter().enumerate() {
        let _ = writeln!(
            out,
            "resource {i} {} source {} args {:?} ty {:?}",
            plan.str(r.name),
            plan.str(r.source),
            r.args,
            r.ty
        );
    }
    for (i, a) in plan.actions.iter().enumerate() {
        let _ = writeln!(
            out,
            "action {i} {} params {:?} writes {:?}",
            plan.str(a.name),
            a.params,
            a.writes
        );
        code(plan, a.body, &mut out);
    }
    for (i, t) in plan.timers.iter().enumerate() {
        let _ = writeln!(
            out,
            "timer {i} {} every {} action {:?} once {} frame {} gated {} keyed {}",
            plan.str(t.name),
            t.interval_ms,
            t.action,
            t.once,
            t.frame,
            t.gated,
            t.keyed
        );
    }
    for (i, n) in plan.nodes.iter().enumerate() {
        let _ = writeln!(
            out,
            "node {i} type {} parent {:?} arm {:?} order {}",
            n.node_type, n.parent, n.arm, n.order
        );
        for b in n.bindings.iter() {
            let row = plan.binding(b);
            let _ = writeln!(out, "    binding {:?} id {}", row.kind, row.id);
            code(plan, row.expr, &mut out);
        }
        for h in n.handlers.iter() {
            let row = plan.handler(h);
            let _ = writeln!(
                out,
                "    handler {:?} action {:?} args {:?}",
                row.event, row.action, row.args
            );
        }
    }
    components(plan, &mut out);
    for (i, r) in plan.regions.iter().enumerate() {
        let _ = writeln!(
            out,
            "region {i} {:?} parent {:?} arm {:?} order {} arms {:?}",
            r.kind, r.parent, r.arm, r.order, r.arms
        );
        code(plan, r.subject, &mut out);
    }
    out
}
