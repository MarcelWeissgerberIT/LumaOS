#ifdef __APPLE__
#define _DARWIN_C_SOURCE 1
#endif
// Portabler Mikrobenchmark für POSIX-Systeme, C11. Siehe README.md.
// Ein Messlauf umfasst das Aufwecken, die Arbeit und die Abschlussmeldung.
// Die Berechnung verwendet int8-Eingaben, int32-Summen und keine Benutzerdaten.
#define _POSIX_C_SOURCE 200809L
#include <errno.h>
#include <inttypes.h>
#include <pthread.h>
#include <stdatomic.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <unistd.h>
#if defined(__aarch64__) && defined(__ARM_FEATURE_DOTPROD) && !defined(GENERIC)
#include <arm_neon.h>
#define IMPL "arm-dotprod"
#else
#define IMPL "c"
#endif

#ifndef TILE
#define TILE 64
#endif
_Static_assert(TILE > 0 && 128 % TILE == 0, "TILE must divide 128");
enum { MAX_THREADS=64, COLS=8192 };
typedef struct { int workers, dynamic; } Task;
typedef struct { pthread_t thread; pthread_cond_t wake; int id, ready; } Worker;
static Worker pool[MAX_THREADS];
static pthread_mutex_t lock=PTHREAD_MUTEX_INITIALIZER;
static pthread_cond_t done=PTHREAD_COND_INITIALIZER;
static int stop, pending;
static Task task;
static _Alignas(128) atomic_int next_row;
static _Alignas(128) int8_t x[COLS];
static int rows;
static int8_t *matrix;
static int32_t *out, *correct;

static void check(int e) {
    if (e) { fprintf(stderr,"pthread/alloc: %s\n",strerror(e)); exit(1); }
}
static uint64_t ns(void) {
    struct timespec t;
    if (clock_gettime(CLOCK_MONOTONIC,&t)) { perror("clock_gettime"); exit(1); }
    return (uint64_t)t.tv_sec*1000000000ULL+(uint64_t)t.tv_nsec;
}
static uint32_t step(uint32_t *s) {
    *s ^= *s << 13; *s ^= *s >> 17; *s ^= *s << 5;
    return *s;
}
static int32_t reference(const int8_t *a) {
    int32_t sum=0;
    for(int j=0;j<COLS;j++) sum+=(int)a[j]*x[j];
    return sum;
}
static inline int32_t product(const int8_t *a) {
#if defined(__aarch64__) && defined(__ARM_FEATURE_DOTPROD) && !defined(GENERIC)
    int32x4_t p=vdupq_n_s32(0), q=p, r=p, s=p;
    for(int j=0;j<COLS;j+=64) {
        p=vdotq_s32(p,vld1q_s8(a+j),vld1q_s8(x+j));
        q=vdotq_s32(q,vld1q_s8(a+j+16),vld1q_s8(x+j+16));
        r=vdotq_s32(r,vld1q_s8(a+j+32),vld1q_s8(x+j+32));
        s=vdotq_s32(s,vld1q_s8(a+j+48),vld1q_s8(x+j+48));
    }
    return vaddvq_s32(vaddq_s32(vaddq_s32(p,q),vaddq_s32(r,s)));
#else
    return reference(a);
#endif
}
static void compute(int start,int end) {
    for(int row=start;row<end;row++)
        out[row]=product(matrix+(size_t)row*COLS);
}
static void *worker(void *data) {
    Worker *w=data;
    check(pthread_mutex_lock(&lock));
    while(1) {
        while(!w->ready && !stop) check(pthread_cond_wait(&w->wake,&lock));
        if(stop) break;
        w->ready=0;
        Task t=task;
        check(pthread_mutex_unlock(&lock));
        if(t.dynamic) {
            for(;;) {
                int i=atomic_fetch_add_explicit(&next_row,TILE,memory_order_relaxed);
                if(i>=rows) break;
                compute(i,i+TILE); // rows ist ein Vielfaches von TILE.
            }
        } else {
            compute(rows*w->id/t.workers,rows*(w->id+1)/t.workers);
        }
        check(pthread_mutex_lock(&lock));
        if(--pending==0) check(pthread_cond_signal(&done));
    }
    check(pthread_mutex_unlock(&lock));
    return NULL;
}
static uint64_t measure(Task t) {
    // Komplement als Wächter, damit auch ausgelassene Zeilen auffallen.
    for(int i=0;i<rows;i++) out[i]=~correct[i];
    check(pthread_mutex_lock(&lock));
    task=t; pending=t.workers;
    atomic_store_explicit(&next_row,0,memory_order_relaxed);
    uint64_t start=ns();
    for(int i=0;i<t.workers;i++) {
        pool[i].ready=1;
        check(pthread_cond_signal(&pool[i].wake));
    }
    while(pending) check(pthread_cond_wait(&done,&lock));
    uint64_t elapsed=ns()-start;
    check(pthread_mutex_unlock(&lock));
    if(elapsed==0 || memcmp(correct,out,(size_t)rows*sizeof(*out))!=0) {
        fprintf(stderr,"Ungültige Messung oder Rechenfehler.\n"); exit(2);
    }
    return elapsed;
}
static int arg(const char *s,int max) {
    char *end=NULL;
    long n=strtol(s,&end,10);
    if(*end || n<1 || n>max) { fprintf(stderr,"Erwartet 1 bis %d.\n",max); exit(1); }
    return (int)n;
}
int main(int argc,char **argv) {
    if(argc>5) { fprintf(stderr,"matrix [MiB [max_threads [rounds [seed]]]]\n"); return 1; }
    int mib=argc>1?arg(argv[1],2048):64;
#ifdef _SC_NPROCESSORS_ONLN
    long cpus=sysconf(_SC_NPROCESSORS_ONLN);
#else
    long cpus=1;
#endif
    int count=argc>2?arg(argv[2],MAX_THREADS):(int)(cpus<1?1:cpus>MAX_THREADS?MAX_THREADS:cpus);
    int rounds=argc>3?arg(argv[3],99):7;
    uint32_t seed=argc>4?(uint32_t)arg(argv[4],1000000):41;
    rows=mib*(1048576/COLS);
    size_t bytes=(size_t)rows*COLS;
    void *base=NULL;
    check(posix_memalign(&base,128,bytes));
    matrix=base;
    correct=malloc((size_t)rows*sizeof(*correct));
    out=malloc((size_t)rows*sizeof(*out));
    if(!correct || !out) { perror("malloc"); return 1; }
    uint32_t rng=3217;
    for(int j=0;j<COLS;j++) x[j]=(int8_t)((int)(step(&rng)>>24)-128);
    for(size_t i=0;i<bytes;i+=4) {
        uint32_t u=step(&rng);
        for(unsigned j=0;j<4;j++) matrix[i+j]=(int8_t)((int)((u>>(j*8))&255)-128);
    }
    for(int i=0;i<rows;i++) correct[i]=reference(matrix+(size_t)i*COLS);
    Task list[MAX_THREADS*2];
    for(int i=0;i<count;i++) {
        pool[i].id=i;
        check(pthread_cond_init(&pool[i].wake,NULL));
        check(pthread_create(&pool[i].thread,NULL,worker,&pool[i]));
        list[i*2]=(Task){i+1,0}; list[i*2+1]=(Task){i+1,1};
    }
    measure((Task){count,0}); measure((Task){count,1});
    puts("seed,round,position,mib,implementation,threads,mode,ns,matrix_GB_s");
    rng=seed;
    for(int k=1;k<=rounds;k++) {
        for(int i=count*2-1;i>0;i--) {
            int j=(int)(step(&rng)%(uint32_t)(i+1));
            Task tmp=list[i]; list[i]=list[j]; list[j]=tmp;
        }
        for(int i=0;i<count*2;i++) {
            Task t=list[i]; uint64_t elapsed=measure(t);
            printf("%u,%d,%d,%d,%s,%d,%s,%" PRIu64 ",%.6f\n",seed,k,i+1,mib,IMPL,
                   t.workers,t.dynamic?"dynamic":"static",elapsed,(double)bytes/elapsed);
        }
    }
    check(pthread_mutex_lock(&lock)); stop=1;
    for(int i=0;i<count;i++) check(pthread_cond_signal(&pool[i].wake));
    check(pthread_mutex_unlock(&lock));
    for(int i=0;i<count;i++) {
        check(pthread_join(pool[i].thread,NULL));
        check(pthread_cond_destroy(&pool[i].wake));
    }
    free(out); free(correct); free(matrix);
    return 0;
}
