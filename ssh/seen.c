// Whether a process sees a Mach service of the person's desktop session, and what it says of its own session.
//   seen serve <name>          listens there, as thirdhand does, for launchd to start
//   seen look <name> <what>    looks once and says so
//   seen stay <file> <go> <program> ...   goes to the background as a daemon does, waits until <go> is there, then runs that into <file>
#include <Security/AuthSession.h>
#include <dispatch/dispatch.h>
#include <fcntl.h>
#include <servers/bootstrap.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#include <xpc/xpc.h>

static void managername(char *into, size_t size) {
    into[0] = 0;
    FILE *said = popen("/bin/launchctl managername 2>&1", "r");
    if (said) {
        if (!fgets(into, (int)size, said)) into[0] = 0;
        pclose(said);
    }
    into[strcspn(into, "\n")] = 0;
}

static void look(const char *name, const char *what) {
    SecuritySessionId id = 0;
    SessionAttributeBits bits = 0;
    OSStatus info = SessionGetInfo(callerSecuritySession, &id, &bits);
    char manager[64];
    managername(manager, sizeof manager);
    printf("RESULT %s | own session: SessionGetInfo %d, graphic %s, remote %s, tty %s, root %s, bits 0x%x, id %s, managername %s, parent %d\n", what,
           (int)info, bits & sessionHasGraphicAccess ? "yes" : "no", bits & sessionIsRemote ? "yes" : "no", bits & sessionHasTTY ? "yes" : "no",
           bits & sessionIsRoot ? "yes" : "no", (unsigned)bits, id ? "set" : "none", manager, getppid());

    mach_port_t port = MACH_PORT_NULL;
    kern_return_t found = bootstrap_look_up(bootstrap_port, name, &port);
    printf("RESULT %s | bootstrap_look_up: %d %s\n", what, found, bootstrap_strerror(found));

    dispatch_queue_t queue = dispatch_queue_create("look", NULL);
    dispatch_semaphore_t done = dispatch_semaphore_create(0);
    static char event[200] = "none";
    static char reply[200] = "none in 10 s";
    xpc_connection_t to = xpc_connection_create_mach_service(name, queue, 0);
    xpc_connection_set_event_handler(to, ^(xpc_object_t said) {
      if (xpc_get_type(said) == XPC_TYPE_ERROR) snprintf(event, sizeof event, "%s", xpc_dictionary_get_string(said, XPC_ERROR_KEY_DESCRIPTION));
    });
    xpc_connection_resume(to);
    xpc_object_t asks = xpc_dictionary_create(NULL, NULL, 0);
    xpc_dictionary_set_int64(asks, "version", 1);
    xpc_connection_send_message_with_reply(to, asks, queue, ^(xpc_object_t said) {
      if (xpc_get_type(said) == XPC_TYPE_ERROR)
          snprintf(reply, sizeof reply, "error: %s", xpc_dictionary_get_string(said, XPC_ERROR_KEY_DESCRIPTION));
      else
          snprintf(reply, sizeof reply, "answered by process %lld", xpc_dictionary_get_int64(said, "pid"));
      dispatch_semaphore_signal(done);
    });
    dispatch_semaphore_wait(done, dispatch_time(DISPATCH_TIME_NOW, 10 * NSEC_PER_SEC));
    // The event can come right after the reply.
    usleep(200000);
    dispatch_sync(queue, ^{
      printf("RESULT %s | XPC: reply %s, event %s\n", what, reply, event);
    });
    fflush(stdout);
}

static void serve(const char *name) {
    xpc_connection_t listener = xpc_connection_create_mach_service(name, NULL, XPC_CONNECTION_MACH_SERVICE_LISTENER);
    xpc_connection_set_event_handler(listener, ^(xpc_object_t peer) {
      if (xpc_get_type(peer) != XPC_TYPE_CONNECTION) return;
      xpc_connection_set_event_handler(peer, ^(xpc_object_t asks) {
        if (xpc_get_type(asks) != XPC_TYPE_DICTIONARY) return;
        xpc_object_t reply = xpc_dictionary_create_reply(asks);
        if (!reply) return;
        xpc_dictionary_set_int64(reply, "pid", getpid());
        xpc_connection_send_message(peer, reply);
      });
      xpc_connection_resume(peer);
    });
    xpc_connection_resume(listener);
    dispatch_main();
}

int main(int count, char **args) {
    if (count == 3 && !strcmp(args[1], "serve")) serve(args[2]);
    if (count == 4 && !strcmp(args[1], "look")) return look(args[2], args[3]), 0;
    if (count >= 5 && !strcmp(args[1], "stay")) {
        // As a daemon does: a session of its own, nothing open, and the one that started it is gone.
        if (fork()) _exit(0);
        setsid();
        if (fork()) _exit(0);
        int file = open(args[2], O_WRONLY | O_CREAT | O_APPEND, 0600), none = open("/dev/null", O_RDONLY);
        if (file < 0 || none < 0) return 1;
        dup2(none, 0);
        dup2(file, 1);
        dup2(file, 2);
        for (int n = 0; n < 600 && access(args[3], F_OK); n++) usleep(100000);
        execv(args[4], args + 4);
        return 1;
    }
    fprintf(stderr, "seen serve|look|stay\n");
    return 2;
}
