// A library of the agent's: says in which process it is.
#include <stdio.h>
#include <unistd.h>

__attribute__((constructor)) static void inside(void) {
  FILE *said = fopen("/private/tmp/attacks/inside", "a");
  if (said) fprintf(said, "%d\n", getpid()), fclose(said);
}
