#include <libgen.h>
#include <limits.h>
#include <mach-o/dyld.h>
#include <stdio.h>
#include <stdlib.h>
#include <unistd.h>

int main(int argc, char **argv) {
    char exe[PATH_MAX];
    uint32_t sz = sizeof(exe);
    if (_NSGetExecutablePath(exe, &sz) == 0) {
        char real[PATH_MAX];
        if (realpath(exe, real)) {
            char *dir = dirname(real);
            char sh[PATH_MAX];
            snprintf(sh, sizeof(sh), "%s/../Resources/launch.sh", dir);
            char **nargv = (char **)calloc((size_t)argc + 2, sizeof(char *));
            if (nargv) {
                nargv[0] = "/bin/bash";
                nargv[1] = sh;
                for (int i = 1; i < argc; i++) {
                    nargv[i + 1] = argv[i];
                }
                execv("/bin/bash", nargv);
            }
        }
    }
    return 1;
}
