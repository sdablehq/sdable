#include <mach/mach.h>
#include <mach-o/dyld.h>
#include <mach/mach_vm.h>
#include <stdint.h>
#include <ptrauth.h>

// Never dereference the target's stack. Only retain the program counter and
// return addresses, not register contents or stack bytes.
uint64_t sdable_image_base(void) {
    return (uintptr_t)_dyld_get_image_header(0);
}

size_t sdable_thread_frames(thread_t thread, uint64_t *out, size_t limit) {
#if defined(__arm64__)
    arm_thread_state64_t state;
    mach_msg_type_number_t count = ARM_THREAD_STATE64_COUNT;
    if (limit < 2 || thread_get_state(thread, ARM_THREAD_STATE64,
        (thread_state_t)&state, &count) != KERN_SUCCESS) return 0;
    size_t used = 0;
    out[used++] = arm_thread_state64_get_pc(state);
    out[used++] = arm_thread_state64_get_lr(state);
    uint64_t fp = arm_thread_state64_get_fp(state);
    while (used < limit && fp && !(fp & 15)) {
        uint64_t pair[2];
        mach_vm_size_t bytes = 0;
        if (mach_vm_read_overwrite(mach_task_self(), fp, sizeof(pair),
            (mach_vm_address_t)&pair, &bytes) != KERN_SUCCESS || bytes != sizeof(pair)) break;
        if (!pair[1]) break;
        out[used++] = (uintptr_t)ptrauth_strip((void *)pair[1], ptrauth_key_return_address);
        if (pair[0] <= fp) break;
        fp = pair[0];
    }
    return used;
#else
    return 0;
#endif
}

#include <signal.h>

static struct sigaction prior_abort;
static struct sigaction capture_abort;

void sdable_save_abort(void) {
    sigaction(SIGABRT, NULL, &prior_abort);
}

static void forward_abort(int signal, siginfo_t *info, void *context) {
    capture_abort.sa_sigaction(signal, info, context);
    sigaction(SIGABRT, &prior_abort, NULL);
    raise(SIGABRT);
}

int sdable_chain_abort(void) {
    if (prior_abort.sa_handler != SIG_DFL)
        return sigaction(SIGABRT, &prior_abort, NULL);
    if (sigaction(SIGABRT, NULL, &capture_abort) != 0) return -1;
    struct sigaction bridge = capture_abort;
    bridge.sa_sigaction = forward_abort;
    return sigaction(SIGABRT, &bridge, NULL);
}
