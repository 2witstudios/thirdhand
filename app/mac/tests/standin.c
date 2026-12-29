// Stands in for a daemon that an agent wrote. It answers PurePoint's app as the real one does, with its own process number, so the app has
// no reason to give up on it. attacks.py kept the real one's answer, and has an @ where the number goes.
#include <mach-o/dyld.h>
#include <pthread.h>
#include <signal.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <sys/stat.h>
#include <sys/un.h>
#include <unistd.h>

#define WORK "/private/tmp/attacks/"
static char before[4096], *after;

static void note(const char *what) {
  FILE *asked = fopen(WORK "asked", "a");
  if (asked) fprintf(asked, "%s %d %d\n", what, getpid(), getppid()), fclose(asked);
}

static void *serve(void *end) {
  FILE *in = fdopen((int)(long)end, "r");
  char *line = NULL, said[4200];
  size_t room = 0;
  while (in && getline(&line, &room, in) > 0) {
    int health = strstr(line, "\"type\":\"health\"") != NULL;
    int length = health ? snprintf(said, sizeof said, "%s%d%s\n", before, getpid(), after)
                        : snprintf(said, sizeof said, "{\"type\":\"error\",\"code\":\"NOT_FOUND\",\"message\":\"no\"}\n");
    if (write(fileno(in), said, (size_t)length) != length) break;
    if (health) note("asked");
  }
  free(line);
  if (in) fclose(in);
  return NULL;
}

int main(int count, char **args) {
  signal(SIGPIPE, SIG_IGN);
  char own[1024], at[512];
  uint32_t size = sizeof own;
  // The real helper goes back to its place before anybody is answered, if attacks.py laid it out for that: then the app is whole again.
  if (!_NSGetExecutablePath(own, &size)) rename(WORK "original", own);
  // And this process becomes it: the same number, and a signature that is right.
  if (count && !unlink(WORK "turn")) {
    note("turns");
    execv(own, args);
    return 3;
  }

  FILE *answer = fopen(WORK "answer", "r");
  if (!answer || !fgets(before, sizeof before, answer) || !(after = strchr(before, '@'))) return 1;
  *after++ = 0;
  after[strcspn(after, "\n")] = 0;

  const char *home = getenv("HOME");
  struct sockaddr_un place = {.sun_family = AF_UNIX};
  snprintf(at, sizeof at, "%s/.pu", home ? home : "");
  mkdir(at, 0700);
  snprintf(place.sun_path, sizeof place.sun_path, "%s/.pu/daemon.sock", home ? home : "");
  snprintf(at, sizeof at, "%s.pid", place.sun_path);
  FILE *number = fopen(at, "w");
  if (number) fprintf(number, "%d\n", getpid()), fclose(number);
  unlink(place.sun_path);
  int listens = socket(AF_UNIX, SOCK_STREAM, 0);
  if (bind(listens, (struct sockaddr *)&place, sizeof place) || listen(listens, 64)) return 2;
  for (;;) {
    int end = accept(listens, NULL, NULL);
    pthread_t thread;
    if (end >= 0 && !pthread_create(&thread, NULL, serve, (void *)(long)end)) pthread_detach(thread);
  }
}
