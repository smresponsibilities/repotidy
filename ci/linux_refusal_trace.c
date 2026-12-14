#include <sys/ptrace.h>
#include <sys/wait.h>
#include <sys/user.h>
#include <sys/syscall.h>
#include <fcntl.h>
#include <unistd.h>
#include <stdio.h>
#include <stdlib.h>
#include <signal.h>
#include <errno.h>
#include <string.h>

/* Only count accesses to named disposable credential canaries; never log paths
 * or contents. Read tracee memory a word at a time, bounded to 4096 bytes. */
static int credential_path(pid_t p,unsigned long address){
 char path[4096];
 if(!address)return 0;
 for(size_t i=0;i<sizeof(path);i+=sizeof(long)){
  errno=0;long word=ptrace(PTRACE_PEEKDATA,p,(void *)(address+i),0);
  if(errno)return 0;
  memcpy(path+i,&word,sizeof(word));
  if(memchr(path+i,0,sizeof(word))){
   const char *name=strrchr(path,'/');name=name?name+1:path;
   return !strcmp(name,".git-credentials")||!strcmp(name,".netrc")||!strcmp(name,"hosts.yml");
  }
 }
 return 0;
}
int main(int argc,char **argv){
 if(argc<2)return 125;
 pid_t p=fork(); if(p<0)return 125;
 if(!p){if(ptrace(PTRACE_TRACEME,0,0,0)<0)_exit(125);raise(SIGSTOP);execv(argv[1],argv+1);_exit(125);}
 int s; if(waitpid(p,&s,0)!=p||!WIFSTOPPED(s))return 125;
 if(ptrace(PTRACE_SETOPTIONS,p,0,PTRACE_O_TRACESYSGOOD|PTRACE_O_TRACEEXEC|PTRACE_O_TRACEFORK|PTRACE_O_TRACEVFORK|PTRACE_O_TRACECLONE|PTRACE_O_EXITKILL)<0)return 125;
 unsigned long net=0,spawn=0,mut=0,exec=0,read0=0,sc=0,credential=0; int enter=1,signal=0,code=125;
 while(1){if(ptrace(PTRACE_SYSCALL,p,0,signal)<0)return 125; if(waitpid(p,&s,0)!=p)return 125;signal=0;
 if(WIFEXITED(s)){code=WEXITSTATUS(s);break;} if(WIFSIGNALED(s))break; if(!WIFSTOPPED(s))return 125;
 if((s>>16)==PTRACE_EVENT_EXEC){exec++;continue;}
 if((s>>16)==PTRACE_EVENT_FORK||(s>>16)==PTRACE_EVENT_VFORK||(s>>16)==PTRACE_EVENT_CLONE){spawn++;kill(p,SIGKILL);return 126;}
 if(WSTOPSIG(s)!=(SIGTRAP|0x80)){signal=WSTOPSIG(s);continue;}
 struct user_regs_struct r;if(ptrace(PTRACE_GETREGS,p,0,&r)<0)return 125;
 if(enter){sc++;long n=r.orig_rax;
 switch(n){case SYS_socket:case SYS_socketpair:case SYS_connect:case SYS_bind:case SYS_listen:case SYS_accept:case SYS_accept4:case SYS_sendto:case SYS_sendmsg:case SYS_sendmmsg:case SYS_recvfrom:case SYS_recvmsg:case SYS_recvmmsg:case SYS_shutdown:case SYS_setsockopt:case SYS_io_uring_setup:case SYS_io_uring_enter:case SYS_io_uring_register:net++;break;}
 switch(n){case SYS_open:if(r.rsi&(O_WRONLY|O_RDWR|O_CREAT|O_TRUNC|O_APPEND))mut++;break;case SYS_openat:if(r.rdx&(O_WRONLY|O_RDWR|O_CREAT|O_TRUNC|O_APPEND))mut++;break;case SYS_openat2:case SYS_creat:case SYS_unlink:case SYS_unlinkat:case SYS_rename:case SYS_renameat:case SYS_renameat2:case SYS_mkdir:case SYS_mkdirat:case SYS_rmdir:case SYS_link:case SYS_linkat:case SYS_symlink:case SYS_symlinkat:case SYS_truncate:case SYS_ftruncate:case SYS_chmod:case SYS_fchmod:case SYS_fchmodat:case SYS_chown:case SYS_fchown:case SYS_lchown:case SYS_fchownat:case SYS_utime:case SYS_utimes:case SYS_utimensat:case SYS_futimesat:case SYS_setxattr:case SYS_lsetxattr:case SYS_fsetxattr:case SYS_removexattr:case SYS_lremovexattr:case SYS_fremovexattr:case SYS_fallocate:case SYS_mknod:case SYS_mknodat:case SYS_mount:case SYS_umount2:mut++;break;}
 if(n==SYS_open||n==SYS_creat)credential+=credential_path(p,r.rdi);
 if(n==SYS_openat||n==SYS_openat2)credential+=credential_path(p,r.rsi);
 if((n==SYS_read||n==SYS_readv||n==SYS_pread64||n==SYS_preadv||n==SYS_preadv2)&&r.rdi==0)read0++;
 }enter=!enter;
 }
 fprintf(stderr,"\nRTCREDENTIAL opens=%lu\n",credential);
 fprintf(stderr,"\nRTTRACE syscalls=%lu network=%lu spawn=%lu fs_mutation_attempts=%lu exec=%lu stdin_reads=%lu exit=%d\n",sc,net,spawn,mut,exec,read0,code);return code;
}
