// Message sends that cannot take the app down. Each one checks respondsToSelector: first and
// runs inside @try, so a selector Apple renamed, or an exception thrown inside a private class,
// comes back as a status instead of unwinding.
//
// This is Objective-C and not objc2's `exception::catch` on purpose: the release build uses
// panic = "abort", where an exception that reaches a Rust frame ends the process. Here no Rust
// frame sits between the @try and the send. Used from src/mac/guard.rs.
#import <Foundation/Foundation.h>
#include <objc/message.h>
#include <stdbool.h>

enum { SENT = 0, MISSING = 1, THREW = 2 };

#define GUARDED(send)                                  \
  SEL sel = sel_registerName(name);                    \
  @try {                                               \
    if (!obj || ![obj respondsToSelector:sel]) return MISSING; \
    send;                                              \
    return SENT;                                       \
  } @catch (...) {                                     \
    return THREW;                                      \
  }

int haffa_responds(id obj, const char *name) { GUARDED((void)0) }

int haffa_send_id(id obj, const char *name, id *out) { GUARDED(*out = ((id(*)(id, SEL))objc_msgSend)(obj, sel)) }

int haffa_send_id_at(id obj, const char *name, NSUInteger i, id *out) {
  GUARDED(*out = ((id(*)(id, SEL, NSUInteger))objc_msgSend)(obj, sel, i))
}

int haffa_send_u64(id obj, const char *name, uint64_t *out) {
  GUARDED(*out = ((uint64_t(*)(id, SEL))objc_msgSend)(obj, sel))
}

int haffa_send_f32_for(id obj, const char *name, uint64_t key, float *out) {
  GUARDED(*out = ((float (*)(id, SEL, uint64_t))objc_msgSend)(obj, sel, key))
}

int haffa_send_set_f32_for(id obj, const char *name, float value, uint64_t key, bool *out) {
  GUARDED(*out = ((BOOL(*)(id, SEL, float, uint64_t))objc_msgSend)(obj, sel, value, key))
}
