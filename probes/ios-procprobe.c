#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#include <sys/sysctl.h>
#include <dlfcn.h>
#include <errno.h>

extern int proc_pidinfo(int, int, unsigned long long, void *, int);
extern int proc_listallpids(void *, int);
extern int proc_listpids(unsigned, unsigned, void *, int);

typedef struct {
  unsigned pbi_flags, pbi_status, pbi_xstatus, pbi_pid, pbi_ppid;
  unsigned pbi_uid, pbi_gid, pbi_ruid, pbi_rgid, pbi_svuid, pbi_svgid, rfu_1;
  char pbi_comm[16];
  char pbi_name[32];
  unsigned pbi_nfiles, pbi_pgid, pbi_pjobc, e_tdev, e_tpgid;
  int pbi_nice;
  unsigned long long pbi_start_tvsec, pbi_start_tvusec;
} bsdinfo;

int main(void) {
  pid_t self = getpid();
  bsdinfo info;
  memset(&info, 0, sizeof info);
  int ret = proc_pidinfo(self, 3, 0, &info, sizeof info);
  printf("proc_pidinfo(self) ret=%d errno=%d (%s)\n", ret, errno, strerror(errno));
  // shortbsdinfo flavor=13
  {
    char sb[64];
    memset(sb, 0, sizeof sb);
    int r2 = proc_pidinfo(self, 13, 0, sb, sizeof sb);
    printf("shortbsdinfo(self) ret=%d errno=%d\n", r2, errno);
  }

  // find a lexe process (the agent carrier)
  char buf[4096];
  int n = proc_listallpids(buf, sizeof buf);
  printf("proc_listallpids count=%d\n", n);
  for (int i = 0; i < n / (int)sizeof(pid_t); i++) {
    pid_t pid = ((pid_t *)buf)[i];
    bsdinfo b;
    memset(&b, 0, sizeof b);
    errno = 0;
    int r3 = proc_pidinfo(pid, 3, 0, &b, sizeof b);
    if (r3 != (int)sizeof b) { if (b.pbi_comm[0]) printf("pid=%d flavor3 ret=%d errno=%d\n", pid, r3, errno); continue; }
    if (strncmp(b.pbi_comm, "lexe", 4) != 0) continue;
    printf("lexe pid=%d pgid=%u tpgid=%d\n", pid, b.pbi_pgid, (int)b.e_tpgid);
    // sysctl KERN_PROCARGS2
    int mib[3] = {CTL_KERN, KERN_PROCARGS2, pid};
    size_t sz = 0;
    if (sysctl(mib, 3, NULL, &sz, NULL, 0) != 0) { printf("  sysctl size FAIL\n"); continue; }
    char *ab = malloc(sz);
    if (!ab) continue;
    if (sysctl(mib, 3, ab, &sz, NULL, 0) != 0) { printf("  sysctl read FAIL\n"); free(ab); continue; }
    int argc = *(int *)ab;
    printf("  kprocargs2 ok size=%zu argc=%d\n", sz, argc);
    {
      const char *needles[] = {"cli.js", "lexe", "pi-entry", "var/mobile/.local/bin/lexe", 0};
      for (int k = 0; needles[k]; k++) {
        size_t nlen = strlen(needles[k]);
        for (size_t o = 0; o + nlen <= sz; o++) {
          if (memcmp(ab + o, needles[k], nlen) == 0) { printf("  FOUND %s @ %zu\n", needles[k], o); break; }
        }
      }
      printf("  total size=%zu\n", sz);
    }
    printf("  --- raw dump (first 480 bytes) ---\n");
    for (size_t o = 0; o < sz && o < 480; o += 16) {
      printf("  %04zx: ", o);
      for (size_t j = 0; j < 16 && o + j < sz; j++) printf("%02x ", (unsigned char)ab[o + j]);
      printf(" |");
      for (size_t j = 0; j < 16 && o + j < sz; j++) {
        unsigned char c = ab[o + j];
        printf("%c", (c >= 32 && c < 127) ? c : '.');
      }
      printf("|\n");
    }
    if (argc > 0 && sz > 8) {
      char *p = ab + 4;
      char *exec = p;
      while (*p) p++;
      p++;
      while (*p == 0) p++;
      printf("  exec=%s\n", exec);
      for (int a = 0; a < argc && p < ab + sz; a++) {
        printf("  argv[%d]=%s\n", a, p);
        while (*p && p < ab + sz) p++;
        p++;
      }
    }
    free(ab);
    break;
  }
  return 0;
}
