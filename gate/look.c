// Reads what the system says of a process and of the other end of a socket. For hosted machines.
//   look process <pid> <requirement>   its token, and whether it passes the check planned in docs/questions.md
//   look sockets                       whose token a socket gives once its first owner has changed or gone
#include <Security/Security.h>
#include <bsm/libbsm.h>
#include <mach/mach.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <sys/un.h>
#include <sys/wait.h>
#include <unistd.h>

static OSStatus code_of(audit_token_t token, SecCodeRef *code) {
    CFDataRef data = CFDataCreate(NULL, (const UInt8 *)&token, sizeof token);
    const void *key = kSecGuestAttributeAudit, *value = data;
    CFDictionaryRef which = CFDictionaryCreate(NULL, &key, &value, 1, &kCFTypeDictionaryKeyCallBacks, &kCFTypeDictionaryValueCallBacks);
    OSStatus status = SecCodeCopyGuestWithAttributes(NULL, which, kSecCSDefaultFlags, code);
    CFRelease(which); CFRelease(data);
    return status;
}

static int process(pid_t pid, const char *text) {
    mach_port_t task; audit_token_t token; mach_msg_type_number_t n = TASK_AUDIT_TOKEN_COUNT;
    kern_return_t named = task_name_for_pid(mach_task_self(), pid, &task);
    kern_return_t told = named ? named : task_info(task, TASK_AUDIT_TOKEN, (task_info_t)&token, &n);
    if (told) { printf("{\"error\":\"no token: %d\"}\n", told); return 1; }
    SecRequirementRef requirement = NULL; SecCodeRef code = NULL; SecStaticCodeRef file = NULL;
    CFStringRef string = CFStringCreateWithCString(NULL, text, kCFStringEncodingUTF8);
    OSStatus made = SecRequirementCreateWithString(string, kSecCSDefaultFlags, &requirement);
    OSStatus found = code_of(token, &code);
    if (made || found) { printf("{\"error\":\"requirement %d, code %d\"}\n", (int)made, (int)found); return 1; }
    OSStatus running = SecCodeCheckValidity(code, kSecCSDefaultFlags, requirement);
    SecCodeCopyStaticCode(code, kSecCSDefaultFlags, &file);
    OSStatus on_disk = SecStaticCodeCheckValidity(file, kSecCSDefaultFlags, requirement);
    OSStatus nested = SecStaticCodeCheckValidity(file, kSecCSCheckNestedCode | kSecCSStrictValidate | kSecCSCheckAllArchitectures, requirement);
    CFDictionaryRef facts = NULL; uint32_t flags = 0;
    if (!SecCodeCopySigningInformation(file, kSecCSSigningInformation, &facts)) {
        CFNumberRef number = CFDictionaryGetValue(facts, kSecCodeInfoFlags);
        if (number) CFNumberGetValue(number, kCFNumberSInt32Type, &flags);
    }
    printf("{\"pid\":%d,\"version\":%d,\"running\":%d,\"on_disk\":%d,\"nested\":%d,\"hardened\":%s}\n", audit_token_to_pid(token),
           audit_token_to_pidversion(token), (int)running, (int)on_disk, (int)nested, flags & kSecCodeSignatureRuntime ? "true" : "false");
    return 0;
}

static void ask(int s, const char *when) {
    audit_token_t token; socklen_t size = sizeof token;
    if (getsockopt(s, SOL_LOCAL, LOCAL_PEERTOKEN, &token, &size)) { printf("{\"when\":\"%s\",\"error\":\"getsockopt\"}\n", when); return; }
    SecCodeRef code = NULL; char path[1024] = ""; CFURLRef url = NULL;
    OSStatus found = code_of(token, &code);
    if (!found && !SecCodeCopyPath(code, kSecCSDefaultFlags, &url)) CFURLGetFileSystemRepresentation(url, true, (UInt8 *)path, sizeof path);
    const char *name = strrchr(path, '/');
    printf("{\"when\":\"%s\",\"pid\":%d,\"version\":%d,\"code\":%d,\"program\":\"%s\"}\n", when, audit_token_to_pid(token), audit_token_to_pidversion(token), (int)found, name ? name + 1 : "");
}

static int until(int fd) { char c; return read(fd, &c, 1) == 1; }

// `turns`: the client runs another program on the same process. Otherwise it hands the socket to a child and ends.
static int one(int turns) {
    char dir[] = "/tmp/look.XXXXXX"; struct sockaddr_un at = {.sun_family = AF_UNIX};
    if (!mkdtemp(dir)) return 1;
    snprintf(at.sun_path, sizeof at.sun_path, "%s/s", dir);
    int listening = socket(AF_UNIX, SOCK_STREAM, 0), go[2], done[2];
    if (bind(listening, (void *)&at, sizeof at) || listen(listening, 1) || pipe(go) || pipe(done)) return 1;
    pid_t client = fork();
    if (!client) {
        int s = socket(AF_UNIX, SOCK_STREAM, 0);
        if (connect(s, (void *)&at, sizeof at) || !until(go[0])) _exit(1);
        if (turns) execl("/bin/sleep", "sleep", "20", NULL);
        pid_t child = fork();
        if (!child) { write(done[1], "x", 1); sleep(20); _exit(0); }
        _exit(0);
    }
    int s = accept(listening, NULL, NULL);
    ask(s, turns ? "the client as it connected" : "the first owner is there");
    write(go[1], "x", 1);
    if (turns) {
        // Until the process runs the other program. `ps` says so.
        char command[80]; snprintf(command, sizeof command, "ps -o comm= -p %d | grep -q sleep", client);
        for (int i = 0; i < 100 && system(command); i++) usleep(50000);
        ask(s, "it runs another program now");
        kill(client, SIGKILL); waitpid(client, NULL, 0);
        ask(s, "it was killed");
    } else {
        until(done[0]); waitpid(client, NULL, 0);
        ask(s, "the first owner is gone, its child holds the socket");
    }
    unlink(at.sun_path); rmdir(dir);
    return 0;
}

int main(int count, char **args) {
    setvbuf(stdout, NULL, _IOLBF, 0);
    if (count == 4 && !strcmp(args[1], "process")) return process(atoi(args[2]), args[3]);
    if (count == 2 && !strcmp(args[1], "sockets")) return one(1) | one(0);
    return 2;
}
