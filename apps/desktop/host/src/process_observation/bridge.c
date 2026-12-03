// Keep Darwin SDK layout on the C side; Rust receives only observation facts.
#include <sys/types.h>
#include <sys/sysctl.h>
#include <sys/proc.h>
#include <stdint.h>
#include <errno.h>
#include <string.h>

struct sdable_process_observation {
    int64_t seconds;
    int64_t micros;
    int32_t pid;
    int32_t parent;
    int32_t group;
    int32_t status;
    size_t read_size;
    size_t record_size;
};

int sdable_observe_process(int32_t pid, struct sdable_process_observation *out) {
    struct kinfo_proc info;
    int mib[] = {CTL_KERN, KERN_PROC, KERN_PROC_PID, pid};
    size_t size = sizeof(info);
    memset(&info, 0, sizeof(info));
    memset(out, 0, sizeof(*out));
    out->record_size = sizeof(info);
    if (sysctl(mib, 4, &info, &size, NULL, 0) != 0) {
        return errno;
    }
    out->read_size = size;
    if (size == sizeof(info)) {
        out->seconds = info.kp_proc.p_starttime.tv_sec;
        out->micros = info.kp_proc.p_starttime.tv_usec;
        out->pid = info.kp_proc.p_pid;
        out->parent = info.kp_eproc.e_ppid;
        out->group = info.kp_eproc.e_pgid;
        out->status = info.kp_proc.p_stat;
    }
    return 0;
}
