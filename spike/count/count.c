// Loaded into either reader with DYLD_INSERT_LIBRARIES: counts its Accessibility calls and the time spent in them,
// from outside, so "the same calls" is measured. Not loaded while speed is compared.
#include <ApplicationServices/ApplicationServices.h>
#include <stdatomic.h>
#include <stdio.h>
#include <time.h>
#define EACH(X) X(CopyAttributeValue) X(CopyMultipleAttributeValues) X(SetAttributeValue) X(PerformAction) X(CopyActionNames)
#define VARS(n) static atomic_ullong c_##n, t_##n;
EACH(VARS)
#define TIMED(n, call) uint64_t t = clock_gettime_nsec_np(CLOCK_UPTIME_RAW); AXError e = call; t_##n += clock_gettime_nsec_np(CLOCK_UPTIME_RAW) - t; c_##n++; return e;
static AXError my_CopyAttributeValue(AXUIElementRef a, CFStringRef b, CFTypeRef *c) { TIMED(CopyAttributeValue, AXUIElementCopyAttributeValue(a, b, c)) }
static AXError my_CopyMultipleAttributeValues(AXUIElementRef a, CFArrayRef b, AXCopyMultipleAttributeOptions c, CFArrayRef *d) { TIMED(CopyMultipleAttributeValues, AXUIElementCopyMultipleAttributeValues(a, b, c, d)) }
static AXError my_SetAttributeValue(AXUIElementRef a, CFStringRef b, CFTypeRef c) { TIMED(SetAttributeValue, AXUIElementSetAttributeValue(a, b, c)) }
static AXError my_PerformAction(AXUIElementRef a, CFStringRef b) { TIMED(PerformAction, AXUIElementPerformAction(a, b)) }
static AXError my_CopyActionNames(AXUIElementRef a, CFArrayRef *b) { TIMED(CopyActionNames, AXUIElementCopyActionNames(a, b)) }
#define SWAP(n) __attribute__((used, section("__DATA,__interpose"))) static struct { const void *mine, *theirs; } s_##n = { my_##n, AXUIElement##n };
EACH(SWAP)
#define SAY(n) fprintf(stderr, "%s %llu %llu\n", #n, c_##n, t_##n);
__attribute__((destructor)) static void say(void) { EACH(SAY) }
