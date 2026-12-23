/* Runtime prepended to every program built by `lyangpiler build`. */
#ifdef _WIN32
#define __USE_MINGW_ANSI_STDIO 1
#include <fcntl.h>
#include <io.h>
#else
#define _XOPEN_SOURCE 700
#define _DARWIN_C_SOURCE
#include <signal.h>
#include <unistd.h>
#endif
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

typedef int64_t Num;
typedef double Dec;
typedef struct { int64_t len; const char *p; } Str;
/* Passed by value so the length stays in a register across stores. */
typedef struct { int64_t len; Num *p; } Nums;
typedef struct { int64_t len; Dec *p; } Decs;
typedef struct { int64_t len; Str *p; } Strs;

#define COLD __attribute__((noreturn, cold, noinline))
#define UNLIKELY(x) __builtin_expect(!!(x), 0)

COLD static void fail(int line, const char *message) {
    fflush(stdout);
    fprintf(stderr, "Runtime error at line %d: %s\n", line, message);
    exit(1);
}
COLD static void fail_overflow(int line) { fail(line, "arithmetic overflow"); }
COLD static void fail_zero(int line) { fail(line, "Division by zero"); }
COLD static void fail_index(int line) { fail(line, "index out of bounds"); }

#define ADD(r, a, b, line) if (UNLIKELY(__builtin_add_overflow(a, b, &r))) fail_overflow(line)
#define SUB(r, a, b, line) if (UNLIKELY(__builtin_sub_overflow(a, b, &r))) fail_overflow(line)
#define MUL(r, a, b, line) if (UNLIKELY(__builtin_mul_overflow(a, b, &r))) fail_overflow(line)
#define DIVIDE(r, a, op, b, line) \
    if (UNLIKELY((b) == 0)) fail_zero(line); \
    if (UNLIKELY((b) == -1 && (a) == INT64_MIN)) fail_overflow(line); \
    r = (a) op (b)
#define BOUNDS(a, i, line) if (UNLIKELY((uint64_t)(i) >= (uint64_t)(a).len)) fail_index(line)

/* ponytail: strings and arrays are never freed, so no dangling pointers are
   possible; add reference counting when long-running programs need it. */
static void *need(void *p) {
    if (!p) {
        fflush(stdout);
        fputs("Runtime error: out of memory\n", stderr);
        exit(1);
    }
    return p;
}
/* Explicit size limit (value.rs has the same one): the optimizer may drop an
   unused allocation together with its NULL check. */
#define NEW_ARRAY(T, Item) \
    static T new_##T(Num n, Item fill, int line) { \
        T a = {n, 0}; \
        static const Item zero; \
        int blank = !memcmp(&fill, &zero, sizeof fill); \
        if (n < 0 || n > (INT64_C(1) << 40)) fail(line, "invalid suchi size"); \
        size_t count = n ? (size_t)n : 1; \
        a.p = blank ? calloc(count, sizeof(Item)) : malloc(count * sizeof(Item)); \
        if (!a.p) fail(line, "invalid suchi size"); \
        if (!blank) for (Num i = 0; i < n; i++) a.p[i] = fill; \
        return a; \
    }
NEW_ARRAY(Nums, Num)
NEW_ARRAY(Decs, Dec)
NEW_ARRAY(Strs, Str)
static Str concat(Str a, Str b) {
    char *p = need(malloc((size_t)(a.len + b.len) + 1));
    memcpy(p, a.p, (size_t)a.len);
    memcpy(p + a.len, b.p, (size_t)b.len);
    return (Str){a.len + b.len, p};
}
static Str to_str(Num n) {
    char *p = need(malloc(24));
    return (Str){snprintf(p, 24, "%lld", (long long)n), p};
}
/* Shortest text that reads back as the same decimal, never with an exponent:
   what Rust prints. */
static Str dec_to_str(Dec d) {
    char e[40], *out = need(malloc(400)), *p = out;
    if (d != d) return (Str){3, "NaN"};
    if (signbit(d)) *p++ = '-', d = -d;
    if (d > 1.7976931348623157e308) {
        memcpy(p, "inf", 3);
        return (Str){p + 3 - out, out};
    }
    for (int digits = 0; digits < 17; digits++) {
        snprintf(e, sizeof e, "%.*e", digits, d);
        if (strtod(e, 0) == d) break;
    }
    char *mark = strchr(e, 'e');
    int point = atoi(mark + 1) + 1, n = 0;
    *mark = 0;
    char digits[24];
    for (char *c = e; *c; c++) if (*c >= '0' && *c <= '9') digits[n++] = *c;
    while (n > 1 && digits[n - 1] == '0') n--;
    if (point <= 0) {
        *p++ = '0', *p++ = '.';
        for (int i = point; i < 0; i++) *p++ = '0';
        for (int i = 0; i < n; i++) *p++ = digits[i];
    } else {
        for (int i = 0; i < n || i < point; i++) {
            if (i == point) *p++ = '.';
            *p++ = i < n ? digits[i] : '0';
        }
    }
    return (Str){p - out, out};
}
static int lower(char c) { return c >= 'A' && c <= 'Z' ? c + 32 : c; }
static int same(Str a, Str b) {
    if (a.len != b.len) return 0;
    for (int64_t i = 0; i < a.len; i++)
        if (lower(a.p[i]) != lower(b.p[i])) return 0;
    return 1;
}
static int space(char c) { return c == ' ' || (c >= '\t' && c <= '\r' && c != '\v'); }
static Str trim(Str s) {
    while (s.len && space(s.p[s.len - 1])) s.len--;
    while (s.len && space(*s.p)) s.p++, s.len--;
    return s;
}
static Num parse_num(Str s, int line) {
    s = trim(s);
    int negative = s.len && *s.p == '-';
    if (negative || (s.len && *s.p == '+')) s.p++, s.len--;
    Num n = 0;
    int bad = !s.len;
    for (int64_t i = 0; i < s.len && !bad; i++) {
        int d = s.p[i] - '0';
        bad = d < 0 || d > 9 || __builtin_mul_overflow(n, 10, &n) ||
              (negative ? __builtin_sub_overflow(n, d, &n) : __builtin_add_overflow(n, d, &n));
    }
    if (bad) fail(line, "text is not a number");
    return n;
}
static Dec parse_dec(Str s, int line) {
    s = trim(s);
    int digits = 0, stage = 0; /* 0 whole part, 1 after the point, 2 exponent */
    for (int64_t i = 0; i < s.len; i++) {
        char c = s.p[i];
        if (c >= '0' && c <= '9') digits = 1;
        else if ((c == '+' || c == '-') && (i == 0 || lower(s.p[i - 1]) == 'e')) {}
        else if (c == '.' && stage == 0) stage = 1;
        else if (lower(c) == 'e' && stage < 2 && digits) stage = 2, digits = 0;
        else fail(line, "text is not a number");
    }
    if (!digits) fail(line, "text is not a number");
    char *copy = need(malloc((size_t)s.len + 1));
    memcpy(copy, s.p, (size_t)s.len);
    copy[s.len] = 0;
    Dec d = strtod(copy, 0);
    free(copy);
    return d;
}
static Num dec_to_num(Dec d, int line) {
    if (!(d >= -0x1p63 && d < 0x1p63)) fail(line, "decimal is too large for a number");
    return (Num)d;
}
/* Characters are Unicode code points: count the bytes that start one. */
static Num str_len(Str s) {
    Num n = 0;
    for (int64_t i = 0; i < s.len; i++) n += (s.p[i] & 0xC0) != 0x80;
    return n;
}
static Str slice(Str s, Num from, Num count, int line) {
    Num total = str_len(s), seen = -1;
    if (from < 0 || count < 0 || from > total || count > total - from) fail_index(line);
    int64_t start = s.len, end = s.len;
    for (int64_t i = 0; i < s.len; i++) {
        seen += (s.p[i] & 0xC0) != 0x80;
        if (seen == from && start == s.len) start = i;
        if (seen == from + count) { end = i; break; }
    }
    return (Str){end > start ? end - start : 0, s.p + start};
}
static Str input(void) {
    fputs("> ", stdout);
    fflush(stdout);
    size_t len = 0, cap = 64;
    char *p = need(malloc(cap));
    for (int c; (c = getchar()) != EOF && c != '\n';) {
        if (len == cap) p = need(realloc(p, cap *= 2));
        p[len++] = (char)c;
    }
    return trim((Str){(int64_t)len, p});
}
static void print_num(Num n) { printf("%lld\n", (long long)n); }
static void print_str(Str s) {
    fwrite(s.p, 1, (size_t)s.len, stdout);
    putchar('\n');
}
static void print_dec(Dec d) { print_str(dec_to_str(d)); }

#ifndef _WIN32
/* Runaway recursion hits the guard page; report it instead of a bare crash. */
static void on_segv(int sig) {
    static const char m[] = "Runtime error: too many nested calls\n";
    (void)sig;
    if (write(2, m, sizeof m - 1)) {}
    _exit(1);
}
static void setup(char *self) {
#ifdef TEMPORARY
    unlink(self);
    *strrchr(self, '/') = 0;
    rmdir(self);
#endif
    static char alt[65536];
    stack_t stack = {0};
    stack.ss_sp = alt;
    stack.ss_size = sizeof alt;
    sigaltstack(&stack, 0);
    struct sigaction action = {0};
    action.sa_handler = on_segv;
    action.sa_flags = SA_ONSTACK;
    sigaction(SIGSEGV, &action, 0);
    sigaction(SIGBUS, &action, 0);
}
#else
/* Same line endings everywhere. */
static void setup(char *self) { _setmode(_fileno(stdout), _O_BINARY); _setmode(_fileno(stderr), _O_BINARY); }
#endif

/* ---- program ---- */
