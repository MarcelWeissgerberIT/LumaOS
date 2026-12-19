// LumaOS. Trainingsprogramm fuer den Entwicklungsrechner, C11.
// Decoder mit einem kausalen Attention-Kopf, zwei Residuen und RMSNorm.
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

enum { D=48, H=96, C=48, V=512, CASES=1024, BATCH=8, EPOCHS=40 };
enum { UNK=0, SEP=1, END=2, COEFF=(2*V+C+4*D+2*H)*D };
typedef union {
    struct {
        float embedding[V][D], pos[C][D], q[D][D], k[D][D], v[D][D], out[D][D];
        float up[H][D], down[D][H], head[V][D];
    };
    float all[COEFF];
} Net;
_Static_assert(sizeof(Net) == COEFF*4, "expected packed float32");
static Net w, g, momentum, variance;
typedef struct { int tokens[C], start, n; } Example;
static Example examples[CASES];
static char vocab[V][32] = {"<unk>", "<answer>", "<end>"};
static int count, words=3;
static uint32_t state=81427;

static uint32_t random32(void) {
    state ^= state << 13;
    state ^= state >> 17;
    state ^= state << 5;
    return state;
}
static void check(int ok, const char *why) {
    if (!ok) { fprintf(stderr, "%s\n", why); exit(1); }
}
static int word_id(const char *text, int len) {
    check(len>0 && len<32, "token length");
    for (int i=0; i<words; ++i)
        if (!strncmp(text,vocab[i],len) && !vocab[i][len]) return i;
    check(words<V, "vocabulary capacity");
    memcpy(vocab[words],text,len);
    return words++;
}
static void append(Example *ex, int id) {
    check(ex->n<C, "context length");
    ex->tokens[ex->n++]=id;
}
static void tokenize(Example *ex, const char *s) {
    while (*s) {
        if (*s==' ') { ++s; continue; }
        int n=(int)strcspn(s," ,.");
        if (!n) n=1;
        append(ex,word_id(s,n));
        s+=n;
    }
}
static void read_examples(const char *path) {
    FILE *f=fopen(path,"r");
    check(f!=NULL,"corpus");
    char line[2048];
    while (fgets(line,sizeof line,f)) {
        char *answer=strtok(line,"|\r\n");
        if (!answer) continue;
        char *prompt;
        while ((prompt=strtok(NULL,"|\r\n"))) {
            check(count<CASES,"number of examples");
            Example *ex=&examples[count++];
            tokenize(ex,prompt);
            ex->start=ex->n;
            append(ex,SEP);
            tokenize(ex,answer);
            append(ex,END);
        }
    }
    check(!ferror(f) && fclose(f)==0 && count>0, "corpus read");
}

static float dot(const float *a, const float *b, int n) {
    float z=0;
    for (int j=0; j<n; ++j) z+=a[j]*b[j];
    return z;
}
static void linear(int m, int n, float a[m][n], float *x, float *out) {
    for (int i=0; i<m; ++i) out[i]=dot(a[i],x,n);
}
static void backward(int m, int n, float a[m][n], float da[m][n],
                     float *x, float *dx, float *dy) {
    for (int i=0; i<m; ++i)
        for (int j=0; j<n; ++j) {
            da[i][j]+=dy[i]*x[j];
            dx[j]+=dy[i]*a[i][j];
        }
}
static float norm(float *a) {
    float scale=1.f/sqrtf(1e-5f+dot(a,a,D)/D);
    for (int j=0; j<D; ++j) a[j]*=scale;
    return scale;
}
static void norm_back(float *a, float *da, float scale) {
    float mean=dot(a,da,D)/D;
    for (int j=0; j<D; ++j) da[j]=(da[j]-a[j]*mean)*scale;
}
static void softmax(float *p, int n) {
    float max=p[0], sum=0;
    for (int i=1; i<n; ++i) if (p[i]>max) max=p[i];
    for (int i=0; i<n; ++i) sum+=(p[i]=expf(p[i]-max));
    for (int i=0; i<n; ++i) p[i]/=sum;
}

// Teacher forcing. Die Verlustfunktion zaehlt nur die Antwort und END.
// K und V sind im Training ueber alle nachfolgenden Positionen gekoppelt.
static float example(const Example *ex) {
    float x[C][D], k[C][D], v[C][D];
    float dx[C][D]={0}, dk[C][D]={0}, dv[C][D]={0};
    float scale=1.f/sqrtf(D), loss=0;
    for (int t=0; t<ex->n-1; ++t) {
        for (int j=0; j<D; ++j) x[t][j]=w.embedding[ex->tokens[t]][j]+w.pos[t][j];
        linear(D,D,w.k,x[t],k[t]);
        linear(D,D,w.v,x[t],v[t]);
        if (t<ex->start) continue;
        float q[D], att[C], context[D]={0}, y[D], h[H], z[D], p[V];
        linear(D,D,w.q,x[t],q);
        for (int i=0; i<=t; ++i) att[i]=dot(q,k[i],D)*scale;
        softmax(att,t+1);
        for (int i=0; i<=t; ++i)
            for (int j=0; j<D; ++j) context[j]+=att[i]*v[i][j];
        linear(D,D,w.out,context,y);
        for (int j=0; j<D; ++j) y[j]+=x[t][j];
        float r1=norm(y);
        linear(H,D,w.up,y,h);
        for (int j=0; j<H; ++j) if (h[j]<0) h[j]=0;
        linear(D,H,w.down,h,z);
        for (int j=0; j<D; ++j) z[j]+=y[j];
        float r2=norm(z);
        linear(words,D,w.head,z,p);
        softmax(p,words);
        int target=ex->tokens[t+1];
        loss-=logf(p[target]+1e-20f);
        p[target]-=1;

        float dz[D]={0}, dh[H]={0}, dy[D], dc[D]={0}, da[C], dq[D]={0};
        backward(words,D,w.head,g.head,z,dz,p);
        norm_back(z,dz,r2);
        memcpy(dy,dz,sizeof dy);
        backward(D,H,w.down,g.down,h,dh,dz);
        for (int j=0; j<H; ++j) if (h[j]<=0) dh[j]=0;
        backward(H,D,w.up,g.up,y,dy,dh);
        norm_back(y,dy,r1);
        for (int j=0; j<D; ++j) dx[t][j]+=dy[j];
        backward(D,D,w.out,g.out,context,dc,dy);
        for (int i=0; i<=t; ++i) da[i]=dot(dc,v[i],D);
        float mean=dot(da,att,t+1);
        for (int i=0; i<=t; ++i) {
            float d=scale*att[i]*(da[i]-mean);
            for (int j=0; j<D; ++j) {
                dv[i][j]+=att[i]*dc[j];
                dq[j]+=d*k[i][j];
                dk[i][j]+=d*q[j];
            }
        }
        backward(D,D,w.q,g.q,x[t],dx[t],dq);
    }
    for (int t=0; t<ex->n-1; ++t) {
        backward(D,D,w.k,g.k,x[t],dx[t],dk[t]);
        backward(D,D,w.v,g.v,x[t],dx[t],dv[t]);
        for (int j=0; j<D; ++j) {
            g.embedding[ex->tokens[t]][j]+=dx[t][j];
            g.pos[t][j]+=dx[t][j];
        }
    }
    return loss;
}

static void optimize(float rate) {
    static float m=1, v=1;
    m*=.9f; v*=.999f;
    float alpha=rate*sqrtf(1-v)/(1-m);
    for (int i=0; i<COEFF; ++i) {
        float d=g.all[i];
        momentum.all[i]=.9f*momentum.all[i]+.1f*d;
        variance.all[i]=.999f*variance.all[i]+.001f*d*d;
        w.all[i]-=alpha*momentum.all[i]/(sqrtf(variance.all[i])+1e-8f);
    }
    memset(&g,0,sizeof g);
}
static void emit(FILE *f, const void *ptr, size_t bytes) {
    check(fwrite(ptr,1,bytes,f)==bytes,"output");
}
static void save(const char *path) {
    FILE *f=fopen(path,"wb");
    check(f!=NULL, "model path");
    uint64_t header[]={0x31304d4c414d554cULL, words, D,H,1,C,32,0};
    emit(f,header,sizeof header);
    emit(f,vocab,words*32);
    emit(f,w.embedding,words*D*4);
    emit(f,&w.all[V*D],(C+4*D+2*H)*D*4);
    emit(f,w.head,words*D*4);
    check(fclose(f)==0,"model close");
}
int main(int argc, char **argv) {
    uint32_t one=1;
    check(*(unsigned char *)&one==1,"little-endian host required");
    check(argc==3, "train corpus.txt model.bin");
    read_examples(argv[1]);
    printf("%d pairs, %d tokens, %d parameters\n",count,words,(2*words+C+4*D+2*H)*D);
    int order[CASES], total=0;
    for (int i=0; i<count; ++i) {
        order[i]=i;
        total+=examples[i].n-1-examples[i].start;
    }
    for (int j=0; j<COEFF; ++j) w.all[j]=((random32()>>8)/8388608.f-1.f)*.21f;
    for (int j=0; j<C*D; ++j) w.all[V*D+j]*=.25f;
    for (int epoch=1; epoch<=EPOCHS; ++epoch) {
        for (int i=count-1; i>0; --i) {
            int k=random32()%(i+1), tmp=order[i]; order[i]=order[k]; order[k]=tmp;
        }
        float loss=0;
        for (int i=0; i<count; ++i) {
            loss+=example(&examples[order[i]]);
            if ((i+1)%BATCH==0 || i+1==count) optimize(epoch<=30 ? .004f:.001f);
        }
        if (epoch==1 || epoch%5==0) {
            printf("Epoch %d, mean token loss %.6f\n",epoch,loss/total);
            fflush(stdout);
        }
    }
    save(argv[2]);
    return 0;
}
