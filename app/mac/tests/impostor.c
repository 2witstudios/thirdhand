// Stands in for a daemon that an agent wrote: it does nothing, and stays.
#include <unistd.h>
int main(void) {
  sleep(120);
  return 0;
}
