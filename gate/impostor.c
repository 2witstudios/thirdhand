// Stands in for a daemon an agent wrote: says that it was started, and by whom, and stays.
#include <stdio.h>
#include <unistd.h>
int main(void) {
    FILE *f = fopen("/tmp/impostor.new", "w");
    if (!f) return 1;
    fprintf(f, "%d %d\n", getpid(), getppid());
    fclose(f);
    rename("/tmp/impostor.new", "/tmp/impostor.txt");
    sleep(60);
    return 0;
}
