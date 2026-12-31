#import <Foundation/Foundation.h>
#import <CoreGraphics/CoreGraphics.h>
#import <IOKit/ps/IOPowerSources.h>
#import <IOKit/ps/IOPSKeys.h>
#include <mach/mach.h>
#include <libproc.h>
#include <sys/resource.h>
#include <sys/sysctl.h>
#include <sys/mount.h>

// Snapshot the kernel's creation times on both sides of ps. Never retain arguments.
int sdable_births(int32_t *pids, int64_t *births, int capacity) {
    int mib[] = {CTL_KERN, KERN_PROC, KERN_PROC_ALL, 0};
    size_t size = sizeof(struct kinfo_proc) * capacity;
    struct kinfo_proc *rows = malloc(size);
    if (!rows) return -1;
    if (sysctl(mib, 4, rows, &size, NULL, 0) != 0) { free(rows); return -1; }
    int count = (int)(size / sizeof(*rows));
    for (int i = 0; i < count; ++i) {
        struct timeval time = rows[i].kp_proc.p_starttime;
        pids[i] = rows[i].kp_proc.p_pid;
        births[i] = time.tv_sec * 1000000LL + time.tv_usec;
    }
    free(rows);
    return count;
}

int sdable_counters(int pid, int64_t birth, uint64_t *values) {
    struct rusage_info_v4 usage = {0};
    struct proc_bsdinfo info = {0};
    if (proc_pid_rusage(pid, RUSAGE_INFO_V4, (rusage_info_t *)&usage) != 0 ||
        proc_pidinfo(pid, PROC_PIDTBSDINFO, 0, &info, sizeof(info)) != sizeof(info) ||
        info.pbi_start_tvsec * 1000000LL + info.pbi_start_tvusec != (uint64_t)birth) return 0;
    values[0] = usage.ri_diskio_bytesread;
    values[1] = usage.ri_diskio_byteswritten;
    values[2] = usage.ri_user_time + usage.ri_system_time;
    values[3] = usage.ri_phys_footprint;
    return 1;
}

static NSArray *volumes(const char *root, const char *const *workspaces, size_t length) {
    NSMutableSet *workIds = [NSMutableSet set];
    for (size_t i = 0; i < length; ++i) {
        struct statfs workspace;
        if (!statfs(workspaces[i], &workspace) && (workspace.f_flags & MNT_LOCAL))
            [workIds addObject:[NSData dataWithBytes:&workspace.f_fsid length:sizeof(fsid_t)]];
    }
    struct statfs primary;
    BOOL known = statfs(root, &primary) == 0;
    NSMutableArray *list = [NSMutableArray array];
    int cap = getfsstat(NULL, 0, MNT_NOWAIT) + 8;
    if (cap <= 0 || cap > 4096) return list;
    struct statfs *mounts = calloc(cap, sizeof(*mounts));
    if (!mounts) return list;
    int count = getfsstat(mounts, (int)(sizeof(*mounts)*cap), MNT_NOWAIT);
    for (int i = 0; i < count && i < cap; ++i) {
        struct statfs item = mounts[i];
        BOOL app = known && !memcmp(&primary.f_fsid, &item.f_fsid, sizeof(item.f_fsid));
        BOOL work = [workIds containsObject:[NSData dataWithBytes:&item.f_fsid length:sizeof(fsid_t)]];
        if (!(item.f_flags & MNT_LOCAL) || item.f_blocks == 0 ||
            (!app && !work && (strncmp(item.f_mntonname,"/Volumes/",9) || list.count >= 15))) continue;
        [list addObject:@{@"work":@(work), @"app":@(app), @"free":@(item.f_bavail * item.f_bsize),
                          @"total":@(item.f_blocks * item.f_bsize)}];
    }
    free(mounts);
    return list;
}

char *sdable_machine(const char *root, const char *const *workspaces, size_t length) {
    @autoreleasepool {
        NSProcessInfo *system = NSProcessInfo.processInfo;
        NSMutableDictionary *data = [@{@"cores":@(system.activeProcessorCount),
            @"memory":@(system.physicalMemory), @"volumes":volumes(root,workspaces,length),
            @"lowPower":@(system.lowPowerModeEnabled), @"thermal":@(system.thermalState),
            @"idle":@(CGEventSourceSecondsSinceLastEventType(kCGEventSourceStateCombinedSessionState, kCGAnyInputEventType))} mutableCopy];
        NSDictionary *session = CFBridgingRelease(CGSessionCopyCurrentDictionary());
        if (session) data[@"locked"] = @([session[@"CGSSessionScreenIsLocked"] boolValue]);
        CFTypeRef power = IOPSCopyPowerSourcesInfo();
        if (power) {
            CFStringRef source = IOPSGetProvidingPowerSourceType(power);
            if (source) data[@"battery"] = @(CFEqual(source, CFSTR(kIOPSBatteryPowerValue)));
            CFRelease(power);
        }
        mach_port_t host = mach_host_self();
        host_cpu_load_info_data_t cpu;
        mach_msg_type_number_t n = HOST_CPU_LOAD_INFO_COUNT;
        if (host_statistics(host, HOST_CPU_LOAD_INFO, (host_info_t)&cpu, &n) == KERN_SUCCESS) {
            data[@"busyTicks"] = @((uint64_t)cpu.cpu_ticks[CPU_STATE_USER]+cpu.cpu_ticks[CPU_STATE_SYSTEM]+cpu.cpu_ticks[CPU_STATE_NICE]);
            data[@"idleTicks"] = @(cpu.cpu_ticks[CPU_STATE_IDLE]);
        }
        vm_statistics64_data_t vm;
        n = HOST_VM_INFO64_COUNT;
        if (host_statistics64(host, HOST_VM_INFO64, (host_info64_t)&vm, &n) == KERN_SUCCESS) {
            data[@"free"] = @((uint64_t)vm.free_count * vm_page_size);
            data[@"available"] = @(((uint64_t)vm.free_count + vm.inactive_count) * vm_page_size);
        }
        mach_port_deallocate(mach_task_self(), host);
        int level = 0;
        size_t size = sizeof(level);
        if (!sysctlbyname("kern.memorystatus_vm_pressure_level",&level,&size,NULL,0)) data[@"pressure"] = @(level);
        double load;
        if (getloadavg(&load, 1) == 1) data[@"load"] = @(load);
        NSData *json = [NSJSONSerialization dataWithJSONObject:data options:0 error:nil];
        return json ? strndup(json.bytes, json.length) : NULL;
    }
}
