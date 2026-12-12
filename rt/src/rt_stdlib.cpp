// The pure standard functions of Exact's roster that need no linked
// capability: the list builders and the string functions, as JavaScript has
// them (Exact LLP 1088 §9.1, LLP 1006 §3), plus `sin`, `cos` and
// `parseNumber`. A string is held here as UTF-8 and the web counts UTF-16
// code units, so the functions that index text walk the code points and
// count as UTF-16 does; a cut that would leave a lone surrogate half gives
// U+FFFD, as the runner's own `toWellFormed` does.
#include <cmath>
#include <cstdlib>
#include <string>
#include <vector>

#include "exact_rt.h"

namespace rt {
namespace {

// The code point starting at `at`, its byte width in `bytes`. An ill-formed
// byte reads as U+FFFD of width 1, as a lossy decode settles it.
uint32_t decode(const std::string& s, size_t at, size_t& bytes) {
  const auto byte = [&](size_t k) { return static_cast<uint8_t>(s[k]); };
  const uint8_t b = byte(at);
  size_t width = 1;
  uint32_t c = 0xFFFD;
  if (b < 0x80) {
    width = 1;
    c = b;
  } else if ((b & 0xE0) == 0xC0 && at + 1 < s.size()) {
    width = 2;
    c = ((b & 0x1Fu) << 6) | (byte(at + 1) & 0x3Fu);
  } else if ((b & 0xF0) == 0xE0 && at + 2 < s.size()) {
    width = 3;
    c = ((b & 0x0Fu) << 12) | ((byte(at + 1) & 0x3Fu) << 6) | (byte(at + 2) & 0x3Fu);
  } else if ((b & 0xF8) == 0xF0 && at + 3 < s.size()) {
    width = 4;
    c = ((b & 0x07u) << 18) | ((byte(at + 1) & 0x3Fu) << 12) | ((byte(at + 2) & 0x3Fu) << 6) |
        (byte(at + 3) & 0x3Fu);
  }
  bytes = width;
  return c;
}

void append(uint32_t c, std::string& out) {
  if (c < 0x80) {
    out.push_back(static_cast<char>(c));
  } else if (c < 0x800) {
    out.push_back(static_cast<char>(0xC0 | (c >> 6)));
    out.push_back(static_cast<char>(0x80 | (c & 0x3F)));
  } else if (c < 0x10000) {
    out.push_back(static_cast<char>(0xE0 | (c >> 12)));
    out.push_back(static_cast<char>(0x80 | ((c >> 6) & 0x3F)));
    out.push_back(static_cast<char>(0x80 | (c & 0x3F)));
  } else {
    out.push_back(static_cast<char>(0xF0 | (c >> 18)));
    out.push_back(static_cast<char>(0x80 | ((c >> 12) & 0x3F)));
    out.push_back(static_cast<char>(0x80 | ((c >> 6) & 0x3F)));
    out.push_back(static_cast<char>(0x80 | (c & 0x3F)));
  }
}

size_t units(uint32_t c) { return c < 0x10000 ? 1 : 2; }

// The length of `s` in UTF-16 code units, as the web's `String.length`.
size_t utf16_length(const std::string& s) {
  size_t n = 0;
  for (size_t at = 0; at < s.size();) {
    size_t width = 0;
    n += units(decode(s, at, width));
    at += width;
  }
  return n;
}

// `start` or `end` of `String.prototype.slice` against a length: NaN is 0,
// a fraction truncates toward zero, a negative counts from the end.
size_t clamp(double index, size_t len) {
  const double length = static_cast<double>(len);
  const double i = std::isnan(index) ? 0.0 : std::trunc(index);
  if (i < 0) return static_cast<size_t>(std::max(length + i, 0.0));
  return static_cast<size_t>(std::min(i, length));
}

// The UTF-16 range [from, to) of `s`. A character the range cuts in half
// gives U+FFFD, which is what a lone surrogate half settles to.
std::string utf16_slice(const std::string& s, size_t from, size_t to) {
  std::string out;
  size_t u = 0;
  for (size_t at = 0; at < s.size() && u < to;) {
    size_t width = 0;
    const uint32_t c = decode(s, at, width);
    const size_t w = units(c);
    if (u + w > from) {
      append(u >= from && u + w <= to ? c : 0xFFFDu, out);
    }
    u += w;
    at += width;
  }
  return out;
}

// The UTF-16 position of byte `at`.
size_t utf16_at(const std::string& s, size_t at) {
  size_t n = 0;
  for (size_t k = 0; k < at && k < s.size();) {
    size_t width = 0;
    n += units(decode(s, k, width));
    k += width;
  }
  return n;
}

// JavaScript's WhiteSpace and LineTerminator, which `trim` strips.
bool is_space(uint32_t c) {
  return (c >= 0x9 && c <= 0xD) || c == ' ' || c == 0xA0 || c == 0x1680 ||
         (c >= 0x2000 && c <= 0x200A) || c == 0x2028 || c == 0x2029 || c == 0x202F ||
         c == 0x205F || c == 0x3000 || c == 0xFEFF;
}

const std::vector<V>& items(const V& x) {
  static const std::vector<V> none;
  return x.rec ? *x.rec : none;
}

// SameValueZero, which `includes` uses: NaN finds NaN. `strict` is
// `indexOf`'s IsStrictlyEqual, where it does not.
long long position(const V& xs, const V& x, bool strict) {
  const std::vector<V>& list = items(xs);
  for (size_t k = 0; k < list.size(); ++k) {
    const V& item = list[k];
    const bool same = item.k == V::K::Num && x.k == V::K::Num
                          ? item.n == x.n || (!strict && std::isnan(item.n) && std::isnan(x.n))
                      : item.k == V::K::Bool && x.k == V::K::Bool ? item.b == x.b
                      : item.k == V::K::Str && x.k == V::K::Str   ? item.s == x.s
                                                                 : false;
    if (same) return static_cast<long long>(k);
  }
  return -1;
}

}  // namespace

V length(const V& x) {
  return V::num(static_cast<double>(x.k == V::K::List ? x.size() : utf16_length(x.s)));
}

V is_empty(const V& x) {
  return V::boolean(x.k == V::K::List ? x.size() == 0 : x.s.empty());
}

V trim(const V& x) {
  size_t from = 0, to = x.s.size();
  while (from < to) {
    size_t width = 0;
    if (!is_space(decode(x.s, from, width))) break;
    from += width;
  }
  while (to > from) {
    size_t back = to - 1;
    while (back > from && (static_cast<uint8_t>(x.s[back]) & 0xC0) == 0x80) --back;
    size_t width = 0;
    if (!is_space(decode(x.s, back, width))) break;
    to = back;
  }
  return V::str(x.s.substr(from, to - from));
}

V first(const V& x) { return x.size() > 0 ? items(x)[0] : V(); }

V at(const V& x, const V& i) {
  const double index = std::isnan(i.n) ? 0.0 : std::trunc(i.n);
  const double len = static_cast<double>(x.size());
  const double k = index < 0 ? len + index : index;
  if (k < 0 || k >= len) return V();
  return items(x)[static_cast<size_t>(k)];
}

V sum(const V& x) {
  double total = 0;
  for (const V& item : items(x)) total += item.n;
  return V::num(total);
}

V range(const V& x) {
  std::vector<V> out;
  const double n = x.n;
  for (double k = 0; k < n; ++k) out.push_back(V::num(k));
  return V::list(std::move(out));
}

V flat(const V& x) {
  std::vector<V> out;
  for (const V& row : items(x)) {
    for (const V& item : items(row)) out.push_back(item);
  }
  return V::list(std::move(out));
}

V sin(const V& x) { return V::num(std::sin(x.n)); }
V cos(const V& x) { return V::num(std::cos(x.n)); }

V includes(const V& x, const V& y) {
  if (x.k == V::K::List) return V::boolean(position(x, y, false) >= 0);
  return V::boolean(x.s.find(y.s) != std::string::npos);
}

V starts_with(const V& x, const V& y) { return V::boolean(x.s.rfind(y.s, 0) == 0); }

V ends_with(const V& x, const V& y) {
  return V::boolean(x.s.size() >= y.s.size() &&
                    x.s.compare(x.s.size() - y.s.size(), y.s.size(), y.s) == 0);
}

V index_of(const V& x, const V& y) {
  if (x.k == V::K::List) return V::num(static_cast<double>(position(x, y, true)));
  const size_t at = x.s.find(y.s);
  return V::num(at == std::string::npos ? -1.0 : static_cast<double>(utf16_at(x.s, at)));
}

V join(const V& x, const V& sep) {
  std::string out;
  const std::vector<V>& list = items(x);
  for (size_t k = 0; k < list.size(); ++k) {
    if (k) out += sep.s;
    out += to_string(list[k]).s;
  }
  return V::str(std::move(out));
}

V split(const V& x, const V& sep) {
  std::vector<V> out;
  if (sep.s.empty()) {
    // Each code unit on its own, so an astral character gives two U+FFFD.
    const size_t n = utf16_length(x.s);
    for (size_t k = 0; k < n; ++k) out.push_back(V::str(utf16_slice(x.s, k, k + 1)));
    return V::list(std::move(out));
  }
  size_t from = 0;
  for (;;) {
    const size_t at = x.s.find(sep.s, from);
    if (at == std::string::npos) break;
    out.push_back(V::str(x.s.substr(from, at - from)));
    from = at + sep.s.size();
  }
  out.push_back(V::str(x.s.substr(from)));
  return V::list(std::move(out));
}

V slice(const V& x, const V& from, const V& to) {
  if (x.k == V::K::List) {
    const std::vector<V>& list = items(x);
    const size_t a = clamp(from.n, list.size());
    const size_t b = std::max(clamp(to.n, list.size()), a);
    return V::list(std::vector<V>(list.begin() + static_cast<long>(a),
                                  list.begin() + static_cast<long>(b)));
  }
  const size_t len = utf16_length(x.s);
  const size_t a = clamp(from.n, len), b = clamp(to.n, len);
  return V::str(a >= b ? std::string() : utf16_slice(x.s, a, b));
}

V replace_all(const V& x, const V& find, const V& with) {
  // ECMA-262's GetSubstitution for a string pattern, which has no captures:
  // `$$` is `$`, `$&` the match, `` $` `` what precedes it, `$'` what
  // follows; anything else after `$` is itself.
  const std::string& s = x.s;
  const std::string& needle = find.s;
  const auto substitute = [&](size_t at, const std::string& matched, std::string& out) {
    for (size_t k = 0; k < with.s.size(); ++k) {
      const char c = with.s[k];
      const char next = k + 1 < with.s.size() ? with.s[k + 1] : '\0';
      if (c != '$' || next == '\0') {
        out.push_back(c);
        continue;
      }
      if (next == '$') {
        out.push_back('$');
      } else if (next == '&') {
        out += matched;
      } else if (next == '`') {
        out += s.substr(0, at);
      } else if (next == '\'') {
        out += s.substr(at + matched.size());
      } else {
        out.push_back(c);
        continue;
      }
      ++k;
    }
  };
  std::string out;
  if (needle.empty()) {
    // An empty `find` matches at every code-unit boundary, a pair's halves
    // included, so the text is walked as UTF-16 and cut halves settle.
    const size_t n = utf16_length(s);
    for (size_t k = 0; k <= n; ++k) {
      if (k > 0) out += utf16_slice(s, k - 1, k);
      substitute(0, std::string(), out);
    }
    return V::str(std::move(out));
  }
  size_t from = 0;
  for (;;) {
    const size_t at = s.find(needle, from);
    if (at == std::string::npos) break;
    out += s.substr(from, at - from);
    substitute(at, needle, out);
    from = at + needle.size();
  }
  out += s.substr(from);
  return V::str(std::move(out));
}

V parse_number(const V& x) {
  const std::string text = trim(x).s;
  const char* b = text.c_str();
  size_t i = (text.size() > 0 && (b[0] == '+' || b[0] == '-')) ? 1 : 0;
  const auto digits = [&] {
    const size_t start = i;
    while (i < text.size() && b[i] >= '0' && b[i] <= '9') ++i;
    return i - start;
  };
  const size_t whole = digits();
  size_t fraction = 0;
  if (i < text.size() && b[i] == '.') {
    ++i;
    fraction = digits();
  }
  if (whole + fraction == 0) return V();
  if (i < text.size() && (b[i] == 'e' || b[i] == 'E')) {
    ++i;
    if (i < text.size() && (b[i] == '+' || b[i] == '-')) ++i;
    if (digits() == 0) return V();
  }
  if (i != text.size()) return V();
  return V::num(std::strtod(b, nullptr));
}

V sort_by(const V& x, const V& keys, const V& descending) {
  // One bottom-up merge sort, as the runner's (`runner/src/lists.rs`): a
  // merge takes the right run's head only when its key orders strictly
  // before the left's, so equal keys keep input order either way.
  const std::vector<V>& list = items(x);
  const std::vector<V>& key = items(keys);
  const size_t n = list.size();
  if (key.size() != n) return x;
  const bool down = descending.b;
  const auto before = [&](size_t a, size_t b) {
    const V& p = key[down ? b : a];
    const V& q = key[down ? a : b];
    if (p.k == V::K::Str && q.k == V::K::Str) return p.s < q.s;
    const double u = std::isnan(p.n) ? 0.0 : p.n, v = std::isnan(q.n) ? 0.0 : q.n;
    return u < v;
  };
  std::vector<size_t> src(n), dst(n);
  for (size_t k = 0; k < n; ++k) src[k] = k;
  for (size_t width = 1; width < n; width *= 2) {
    for (size_t lo = 0; lo < n;) {
      const size_t mid = std::min(lo + width, n), hi = std::min(lo + 2 * width, n);
      size_t i = lo, j = mid, k = lo;
      while (i < mid && j < hi) dst[k++] = before(src[j], src[i]) ? src[j++] : src[i++];
      while (i < mid) dst[k++] = src[i++];
      while (j < hi) dst[k++] = src[j++];
      lo = hi;
    }
    src.swap(dst);
  }
  std::vector<V> out;
  out.reserve(n);
  for (size_t k : src) out.push_back(list[k]);
  return V::list(std::move(out));
}

}  // namespace rt
