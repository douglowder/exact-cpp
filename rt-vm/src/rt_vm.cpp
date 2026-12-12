// The plan bytecode interpreter (rt_vm.h). Each case is plan2cpp's C++
// statement for the same opcode (plan2cpp/src/code.rs `statement`).
#include "rt_vm.h"

#include <vector>

namespace rt_vm {

using rt::V;

// Runs `code[from..to)` on the frame `st`/`lc`. A `map` or `filter` callback
// runs its body this way for each item, with the item and its index bound as
// the next two locals, which is how plan2cpp's C++ loop runs it.
static V exec(const Ins* code, uint32_t from, uint32_t to, rt::Ctx& c, V* st, int& sp, V* lc,
              int lp) {
  for (uint32_t pc = from; pc < to;) {
    const Ins& i = code[pc++];
    switch (i.op) {
      case kNumber: st[sp++] = V::num(i.n); break;
      case kBool: st[sp++] = V::boolean(i.a != 0); break;
      case kStr: st[sp++] = V::str(i.s ? i.s : ""); break;
      case kNone: st[sp++] = V(); break;
      case kLoadSlot: st[sp++] = c.slot(i.a); break;
      case kLoadDerive: st[sp++] = c.derive(i.a); break;
      case kLoadResource: st[sp++] = c.resource(i.a); break;
      case kLoadParam: st[sp++] = c.param(i.a); break;
      case kLoadLocal: st[sp++] = lc[i.a]; break;
      case kLoadItem: st[sp++] = c.item(i.a); break;
      case kField: st[sp - 1] = st[sp - 1].field(i.a); break;
      case kRecord:
      case kList: {
        const int n = static_cast<int>(i.op == kRecord ? i.b : i.a);
        sp -= n;
        std::vector<V> items(st + sp, st + sp + n);
        st[sp] = i.op == kRecord ? V::record(std::move(items)) : V::list(std::move(items));
        ++sp;
        break;
      }
      case kNot: st[sp - 1] = V::boolean(!st[sp - 1].b); break;
      case kNeg: st[sp - 1] = V::num(-st[sp - 1].n); break;
      case kSome: break;  // some(v): the runtime holds it as v itself
      case kAdd: case kSub: case kMul: case kDiv: case kRem: case kEq: case kNe: case kLt: case kLe:
      case kGt: case kGe: case kConcat: {
        V rhs = st[--sp];
        V& lhs = st[sp - 1];
        switch (i.op) {
          case kAdd: lhs = rt::add(lhs, rhs); break;
          case kSub: lhs = rt::sub(lhs, rhs); break;
          case kMul: lhs = rt::mul(lhs, rhs); break;
          case kDiv: lhs = rt::div(lhs, rhs); break;
          case kRem: lhs = rt::rem(lhs, rhs); break;
          case kEq: lhs = rt::eq(lhs, rhs); break;
          case kNe: lhs = rt::ne(lhs, rhs); break;
          case kLt: lhs = rt::lt(lhs, rhs); break;
          case kLe: lhs = rt::le(lhs, rhs); break;
          case kGt: lhs = rt::gt(lhs, rhs); break;
          case kGe: lhs = rt::ge(lhs, rhs); break;
          default: lhs = rt::concat(lhs, rhs); break;
        }
        break;
      }
      case kJump: pc = i.a; break;
      case kJumpIfFalse:
        if (!st[--sp].b) pc = i.a;
        break;
      case kJumpIfNone:  // the option stays on the stack for the arm that takes it
        if (st[sp - 1].k == V::K::None) pc = i.a;
        break;
      case kMap:
      case kFilter: {
        const V src = st[--sp];
        std::vector<V> out;
        const size_t n = src.size();
        for (size_t k = 0; k < n; ++k) {
          if (lp + 2 > kMaxLocals) return V();
          lc[lp] = (*src.rec)[k];
          lc[lp + 1] = V::num(static_cast<double>(k));
          exec(code, pc, i.a, c, st, sp, lc, lp + 2);
          const V got = st[--sp];
          if (i.op == kMap) {
            out.push_back(got);
          } else if (got.b) {
            out.push_back(lc[lp]);
          }
        }
        st[sp++] = V::list(std::move(out));
        pc = i.a;
        break;
      }
      case kUnwrap: break;  // unwrap(some(v)): the runtime holds it as v itself
      case kLoadIndex: st[sp++] = c.index(i.a); break;
      case kStoreSlot: c.write(i.a, st[--sp]); break;
      case kPop: --sp; break;
      case kBindLocal: lc[lp++] = st[--sp]; break;
      case kDropLocal: --lp; break;
      case kCall: {
        if (i.a == kNow) {
          st[sp++] = c.now();
        } else if (i.a >= kRouteBase) {
          const int argc = static_cast<int>(i.b);
          sp -= argc;
          st[sp] = c.call(static_cast<uint8_t>(i.a - kRouteBase), &st[sp], argc);
          ++sp;
        } else if (i.b == 1) {
          V& x = st[sp - 1];
          switch (i.a) {
            case kFloor: x = rt::floor(x); break;
            case kCeil: x = rt::ceil(x); break;
            case kRound: x = rt::round(x); break;
            case kToString: x = rt::to_string(x); break;
            case kLength: x = rt::length(x); break;
            case kIsEmpty: x = rt::is_empty(x); break;
            case kTrim: x = rt::trim(x); break;
            case kFirst: x = rt::first(x); break;
            case kSum: x = rt::sum(x); break;
            case kRange: x = rt::range(x); break;
            case kFlat: x = rt::flat(x); break;
            case kSin: x = rt::sin(x); break;
            case kCos: x = rt::cos(x); break;
            case kParseNumber: x = rt::parse_number(x); break;
            default: x = V(); break;
          }
        } else if (i.b == 2) {
          V rhs = st[--sp];
          V& x = st[sp - 1];
          switch (i.a) {
            case kToFixed: x = rt::to_fixed(x, rhs); break;
            case kMax: x = rt::max(x, rhs); break;
            case kMin: x = rt::min(x, rhs); break;
            case kIncludes: x = rt::includes(x, rhs); break;
            case kStartsWith: x = rt::starts_with(x, rhs); break;
            case kEndsWith: x = rt::ends_with(x, rhs); break;
            case kIndexOf: x = rt::index_of(x, rhs); break;
            case kAt: x = rt::at(x, rhs); break;
            case kJoin: x = rt::join(x, rhs); break;
            case kSplit: x = rt::split(x, rhs); break;
            case kConcatLists: x = rt::concat(x, rhs); break;
            default: x = V(); break;
          }
        } else {
          V third = st[--sp];
          V second = st[--sp];
          V& x = st[sp - 1];
          switch (i.a) {
            case kSlice: x = rt::slice(x, second, third); break;
            case kReplaceAll: x = rt::replace_all(x, second, third); break;
            case kSortBy: x = rt::sort_by(x, second, third); break;
            default: x = V(); break;
          }
        }
        break;
      }
      case kCommand: {
        const int argc = static_cast<int>(i.b);
        sp -= argc;
        c.command(i.s, st + sp, argc);
        break;
      }
      case kSend: {
        const int argc = static_cast<int>(i.c);
        sp -= argc;
        c.send(static_cast<uint16_t>(i.a), i.s, st + sp, argc);
        break;
      }
      case kNativeProps: {
        const int n = static_cast<int>(i.a);
        sp -= 2 * n;
        st[sp] = rt::native_props(&st[sp], n);
        ++sp;
        break;
      }
      case kReturn: return sp > 0 ? st[sp - 1] : V();
      default: return V();
    }
  }
  return sp > 0 ? st[sp - 1] : V();
}

V run(const Ins* code, uint32_t count, rt::Ctx& c) {
  V st[kMaxStack];
  V lc[kMaxLocals];
  int sp = 0;
  return exec(code, 0, count, c, st, sp, lc, 0);
}

}  // namespace rt_vm
